use std::collections::HashMap;

use uuid::Uuid;

use crate::enums::PropertyKind;

pub const PRIOR_WEIGHT: f64 = 3.0;
pub const MIN_REVIEWS: i64 = 3;
pub const MIN_AVERAGE: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Badge {
    GuestChoice,
    SecondFavourite,
    ThirdFavourite,
}

impl Badge {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GuestChoice => "guest_choice",
            Self::SecondFavourite => "second_favourite",
            Self::ThirdFavourite => "third_favourite",
        }
    }

    #[must_use]
    pub fn for_rank(rank: usize) -> Option<Self> {
        match rank {
            1 => Some(Self::GuestChoice),
            2 => Some(Self::SecondFavourite),
            3 => Some(Self::ThirdFavourite),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Aggregate {
    pub property_id: Uuid,
    pub slug: Option<String>,
    pub kind: PropertyKind,
    pub published: bool,
    pub count: i64,
    pub average: Option<f64>,
}

#[must_use]
pub fn score(review_count: i64, average: f64, kind_mean: f64) -> f64 {
    let v = review_count.max(0) as f64;
    let m = PRIOR_WEIGHT;
    (v / (v + m)) * average + (m / (v + m)) * kind_mean
}

#[must_use]
pub fn kind_mean(rows: &[Aggregate], kind: PropertyKind) -> Option<f64> {
    let mut total = 0.0;
    let mut reviews = 0_i64;
    for row in rows.iter().filter(|row| row.kind == kind && row.published) {
        if row.count <= 0 {
            continue;
        }
        total += row.average.unwrap_or(0.0) * row.count as f64;
        reviews += row.count;
    }
    (reviews > 0).then(|| total / reviews as f64)
}

#[must_use]
pub fn rank(rows: &[Aggregate]) -> HashMap<Uuid, Badge> {
    let mut badges = HashMap::new();
    for kind in [PropertyKind::Apartment, PropertyKind::Space] {
        let Some(mean) = kind_mean(rows, kind) else {
            continue;
        };
        let mut eligible: Vec<(&Aggregate, f64)> = rows
            .iter()
            .filter(|row| row.kind == kind && row.published && row.count >= MIN_REVIEWS)
            .filter_map(|row| {
                let average = row.average?;
                (average >= MIN_AVERAGE).then(|| (row, score(row.count, average, mean)))
            })
            .collect();
        eligible.sort_by(|(left, left_score), (right, right_score)| {
            right_score
                .total_cmp(left_score)
                .then_with(|| right.count.cmp(&left.count))
                .then_with(|| slug(left).cmp(slug(right)))
        });
        for (index, (row, _)) in eligible.into_iter().take(3).enumerate() {
            if let Some(badge) = Badge::for_rank(index + 1) {
                badges.insert(row.property_id, badge);
            }
        }
    }
    badges
}

fn slug(row: &Aggregate) -> &str {
    row.slug.as_deref().unwrap_or("\u{7f}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, kind: PropertyKind, count: i64, average: f64) -> Aggregate {
        Aggregate {
            property_id: Uuid::new_v4(),
            slug: Some(name.to_owned()),
            kind,
            published: true,
            count,
            average: (count > 0).then_some(average),
        }
    }

    #[test]
    fn the_score_weights_count_against_the_kind_mean() {
        // v = 3, R = 5, C = 4, m = 3 → (3/6)×5 + (3/6)×4 = 4.5.
        assert!((score(3, 5.0, 4.0) - 4.5).abs() < 1e-9);
        // With many reviews the property's own average dominates.
        assert!(score(30, 5.0, 3.0) > score(3, 5.0, 3.0));
        assert!((score(0, 0.0, 4.0) - 4.0).abs() < 1e-9);
    }

    #[test]
    fn a_home_needs_three_published_reviews_and_a_four_point_average() {
        let mut few = row("a-few", PropertyKind::Apartment, 2, 5.0);
        let mut low = row("b-low", PropertyKind::Apartment, 5, 3.9);
        let good = row("c-good", PropertyKind::Apartment, 3, 4.0);
        let few_id = few.property_id;
        let low_id = low.property_id;
        few.published = true;
        low.published = true;
        let badges = rank(&[few, low, good]);
        assert!(!badges.contains_key(&few_id), "two reviews is not enough");
        assert!(!badges.contains_key(&low_id), "3.9 is below the floor");
        assert_eq!(
            badges.values().collect::<Vec<_>>(),
            vec![&Badge::GuestChoice]
        );
    }

    #[test]
    fn an_unpublished_home_never_gets_a_badge_and_never_moves_the_kind_mean() {
        let mut hidden = row("a-hidden", PropertyKind::Apartment, 50, 1.0);
        hidden.published = false;
        let hidden_id = hidden.property_id;
        let visible = row("b-visible", PropertyKind::Apartment, 3, 4.0);
        let visible_id = visible.property_id;
        let c = kind_mean(&[hidden.clone(), visible.clone()], PropertyKind::Apartment).unwrap();
        assert!((c - 4.0).abs() < 1e-9, "only published reviews count");
        let badges = rank(&[hidden, visible]);
        assert!(!badges.contains_key(&hidden_id));
        assert_eq!(badges[&visible_id], Badge::GuestChoice);
    }

    #[test]
    fn each_kind_is_ranked_separately() {
        let apartment = row("a-flat", PropertyKind::Apartment, 3, 4.0);
        let space = row("b-pool", PropertyKind::Space, 3, 4.0);
        let apartment_id = apartment.property_id;
        let space_id = space.property_id;
        let badges = rank(&[apartment, space]);
        assert_eq!(badges[&apartment_id], Badge::GuestChoice);
        assert_eq!(badges[&space_id], Badge::GuestChoice);
    }

    #[test]
    fn the_ranking_takes_three_badges_and_orders_ties_by_count_then_slug() {
        // With C = 4, v = 6 / R = 4 and v = 3 / R = 4 both score exactly 4.0; the larger count
        // wins. Two homes with the same count and average are ordered by slug.
        let big = row("z-big", PropertyKind::Apartment, 6, 4.0);
        let small = row("y-small", PropertyKind::Apartment, 3, 4.0);
        let alpha = row("a-alpha", PropertyKind::Apartment, 3, 4.0);
        let fourth = row("m-fourth", PropertyKind::Apartment, 3, 4.0);
        let ids = [
            big.property_id,
            small.property_id,
            alpha.property_id,
            fourth.property_id,
        ];
        let badges = rank(&[big, small, alpha, fourth]);
        assert_eq!(badges[&ids[0]], Badge::GuestChoice, "count breaks the tie");
        assert_eq!(badges[&ids[2]], Badge::SecondFavourite, "slug ascending");
        assert_eq!(badges[&ids[3]], Badge::ThirdFavourite);
        assert!(
            !badges.contains_key(&ids[1]),
            "only three badges per kind, so the last slug gets none"
        );
    }

    #[test]
    fn a_kind_without_reviews_has_no_badges() {
        let empty = Aggregate {
            property_id: Uuid::new_v4(),
            slug: Some("a-empty".to_owned()),
            kind: PropertyKind::Apartment,
            published: true,
            count: 0,
            average: None,
        };
        assert!(rank(&[empty]).is_empty());
    }
}

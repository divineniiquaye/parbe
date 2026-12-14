use serde::{Deserialize, Deserializer, Serialize};
use superhost_domain::Currency;
use superhost_domain::dates::{parse_date, ser};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use super::error;
use crate::error::AppError;
use crate::extract::double_option;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExpenseCategory {
    Electricity,
    Water,
    Gas,
    Internet,
    TvSubscription,
    WasteCollection,
    ServiceCharge,
    SecurityService,
    GeneratorFuel,
    PropertyRates,
    BulbReplacement,
    AcService,
    Plumbing,
    ElectricalRepair,
    Painting,
    PestControl,
    ApplianceRepair,
    Carpentry,
    Locksmith,
    Roofing,
    GeneratorService,
    WaterTankCleaning,
    Landscaping,
    DeepCleaning,
    CleaningSupplies,
    Toiletries,
    Linens,
    Furniture,
    PaymentFees,
    Other,
}

impl ExpenseCategory {
    pub const ALL: [ExpenseCategory; 30] = [
        Self::Electricity,
        Self::Water,
        Self::Gas,
        Self::Internet,
        Self::TvSubscription,
        Self::WasteCollection,
        Self::ServiceCharge,
        Self::SecurityService,
        Self::GeneratorFuel,
        Self::PropertyRates,
        Self::BulbReplacement,
        Self::AcService,
        Self::Plumbing,
        Self::ElectricalRepair,
        Self::Painting,
        Self::PestControl,
        Self::ApplianceRepair,
        Self::Carpentry,
        Self::Locksmith,
        Self::Roofing,
        Self::GeneratorService,
        Self::WaterTankCleaning,
        Self::Landscaping,
        Self::DeepCleaning,
        Self::CleaningSupplies,
        Self::Toiletries,
        Self::Linens,
        Self::Furniture,
        Self::PaymentFees,
        Self::Other,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Electricity => "electricity",
            Self::Water => "water",
            Self::Gas => "gas",
            Self::Internet => "internet",
            Self::TvSubscription => "tv_subscription",
            Self::WasteCollection => "waste_collection",
            Self::ServiceCharge => "service_charge",
            Self::SecurityService => "security_service",
            Self::GeneratorFuel => "generator_fuel",
            Self::PropertyRates => "property_rates",
            Self::BulbReplacement => "bulb_replacement",
            Self::AcService => "ac_service",
            Self::Plumbing => "plumbing",
            Self::ElectricalRepair => "electrical_repair",
            Self::Painting => "painting",
            Self::PestControl => "pest_control",
            Self::ApplianceRepair => "appliance_repair",
            Self::Carpentry => "carpentry",
            Self::Locksmith => "locksmith",
            Self::Roofing => "roofing",
            Self::GeneratorService => "generator_service",
            Self::WaterTankCleaning => "water_tank_cleaning",
            Self::Landscaping => "landscaping",
            Self::DeepCleaning => "deep_cleaning",
            Self::CleaningSupplies => "cleaning_supplies",
            Self::Toiletries => "toiletries",
            Self::Linens => "linens",
            Self::Furniture => "furniture",
            Self::PaymentFees => "payment_fees",
            Self::Other => "other",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|category| category.as_str() == raw)
    }

    pub fn group(self) -> ExpenseGroup {
        match self {
            Self::Electricity
            | Self::Water
            | Self::Gas
            | Self::Internet
            | Self::TvSubscription
            | Self::WasteCollection
            | Self::ServiceCharge
            | Self::SecurityService
            | Self::GeneratorFuel
            | Self::PropertyRates => ExpenseGroup::Bill,
            Self::BulbReplacement
            | Self::AcService
            | Self::Plumbing
            | Self::ElectricalRepair
            | Self::Painting
            | Self::PestControl
            | Self::ApplianceRepair
            | Self::Carpentry
            | Self::Locksmith
            | Self::Roofing
            | Self::GeneratorService
            | Self::WaterTankCleaning
            | Self::Landscaping
            | Self::DeepCleaning => ExpenseGroup::Repair,
            Self::CleaningSupplies | Self::Toiletries | Self::Linens | Self::Furniture => {
                ExpenseGroup::Supply
            }
            Self::PaymentFees | Self::Other => ExpenseGroup::Other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExpenseGroup {
    Bill,
    Repair,
    Supply,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PayeeKind {
    Vendor,
    Person,
}

impl PayeeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Vendor => "vendor",
            Self::Person => "person",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "vendor" => Some(Self::Vendor),
            "person" => Some(Self::Person),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Inputs
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ExpenseCreate {
    pub property_id: Uuid,
    pub category: ExpenseCategory,
    pub spent_on: String,
    pub amount_minor: i64,
    pub currency: String,
    pub payee: PayeeInput,
    pub description: Option<String>,
    pub reference: Option<String>,
    pub period: Option<PeriodInput>,
    pub maintenance_ticket_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ExpensePatch {
    #[serde(default, deserialize_with = "present")]
    pub property_id: Option<Uuid>,
    #[serde(default, deserialize_with = "present")]
    pub category: Option<ExpenseCategory>,
    #[serde(default, deserialize_with = "present")]
    pub spent_on: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub amount_minor: Option<i64>,
    #[serde(default, deserialize_with = "present")]
    pub currency: Option<String>,
    #[serde(default, deserialize_with = "present")]
    pub payee: Option<PayeeInput>,
    #[serde(default, deserialize_with = "double_option")]
    pub description: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub reference: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub period: Option<Option<PeriodInput>>,
    #[serde(default, deserialize_with = "double_option")]
    pub maintenance_ticket_id: Option<Option<Uuid>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PayeeInput {
    pub name: String,
    pub kind: PayeeKind,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeriodInput {
    pub start: String,
    pub end: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseQuery {
    pub from: Option<String>,
    pub to: Option<String>,
    pub property_id: Option<Uuid>,
    pub category: Option<ExpenseCategory>,
    pub group: Option<ExpenseGroup>,
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RangeQuery {
    pub from: Option<String>,
    pub to: Option<String>,
}

fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    T::deserialize(deserializer).map(Some)
}

// ---------------------------------------------------------------------------------------------
// Validated values
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Period {
    pub start: Date,
    pub end: Date,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpenseValues {
    pub property_id: Uuid,
    pub category: ExpenseCategory,
    pub spent_on: Date,
    pub amount_minor: i64,
    pub currency: String,
    pub payee_name: String,
    pub payee_kind: PayeeKind,
    pub description: String,
    pub reference: String,
    pub period: Option<Period>,
    pub maintenance_ticket_id: Option<Uuid>,
}

impl ExpenseValues {
    pub fn check_period_for_category(&self) -> Result<(), AppError> {
        if self.period.is_some() && self.category.group() != ExpenseGroup::Bill {
            return Err(error::invalid("period", "only a bill has a billing period"));
        }
        Ok(())
    }
}

impl ExpenseCreate {
    pub fn into_values(self) -> Result<ExpenseValues, AppError> {
        let values = ExpenseValues {
            property_id: self.property_id,
            category: self.category,
            spent_on: parse_spent_on(&self.spent_on)?,
            amount_minor: check_amount(self.amount_minor)?,
            currency: check_currency(&self.currency)?,
            payee_name: check_payee_name(&self.payee.name)?,
            payee_kind: self.payee.kind,
            description: check_description(self.description.as_deref().unwrap_or(""))?,
            reference: check_reference(self.reference.as_deref().unwrap_or(""))?,
            period: self.period.map(PeriodInput::into_period).transpose()?,
            maintenance_ticket_id: self.maintenance_ticket_id,
        };
        values.check_period_for_category()?;
        Ok(values)
    }
}

impl ExpensePatch {
    pub fn apply(self, mut values: ExpenseValues) -> Result<ExpenseValues, AppError> {
        if let Some(property_id) = self.property_id {
            values.property_id = property_id;
        }
        if let Some(category) = self.category {
            values.category = category;
        }
        if let Some(raw) = self.spent_on {
            values.spent_on = parse_spent_on(&raw)?;
        }
        if let Some(amount) = self.amount_minor {
            values.amount_minor = check_amount(amount)?;
        }
        if let Some(raw) = self.currency {
            values.currency = check_currency(&raw)?;
        }
        if let Some(payee) = self.payee {
            values.payee_name = check_payee_name(&payee.name)?;
            values.payee_kind = payee.kind;
        }
        match self.description {
            None => {}
            Some(None) => values.description = String::new(),
            Some(Some(raw)) => values.description = check_description(&raw)?,
        }
        match self.reference {
            None => {}
            Some(None) => values.reference = String::new(),
            Some(Some(raw)) => values.reference = check_reference(&raw)?,
        }
        match self.period {
            None => {}
            Some(None) => values.period = None,
            Some(Some(period)) => values.period = Some(period.into_period()?),
        }
        if let Some(ticket) = self.maintenance_ticket_id {
            values.maintenance_ticket_id = ticket;
        }
        values.check_period_for_category()?;
        Ok(values)
    }
}

impl PeriodInput {
    pub fn into_period(self) -> Result<Period, AppError> {
        let start = parse_date(&self.start)
            .ok_or_else(|| error::invalid("period.start", "must be a date as YYYY-MM-DD"))?;
        let end = parse_date(&self.end)
            .ok_or_else(|| error::invalid("period.end", "must be a date as YYYY-MM-DD"))?;
        if end < start {
            return Err(error::invalid(
                "period.end",
                "must be on or after the start",
            ));
        }
        if (end - start).whole_days() > 366 {
            return Err(error::invalid(
                "period.end",
                "must be at most 366 days after the start",
            ));
        }
        Ok(Period { start, end })
    }
}

fn parse_spent_on(raw: &str) -> Result<Date, AppError> {
    parse_date(raw).ok_or_else(|| error::invalid("spentOn", "must be a date as YYYY-MM-DD"))
}

fn check_amount(amount: i64) -> Result<i64, AppError> {
    if amount > 0 {
        Ok(amount)
    } else {
        Err(error::invalid(
            "amountMinor",
            "must be a whole number of minor units above zero",
        ))
    }
}

fn check_currency(raw: &str) -> Result<String, AppError> {
    Currency::parse(raw)
        .map(|currency| currency.as_str().to_owned())
        .map_err(|_| error::invalid("currency", "must be an uppercase ISO 4217 code such as GHS"))
}

fn check_payee_name(raw: &str) -> Result<String, AppError> {
    let name = raw.trim();
    if (1..=120).contains(&name.chars().count()) {
        Ok(name.to_owned())
    } else {
        Err(error::invalid("payee.name", "must be 1 to 120 characters"))
    }
}

fn check_description(raw: &str) -> Result<String, AppError> {
    let text = raw.trim();
    if text.chars().count() <= 2000 {
        Ok(text.to_owned())
    } else {
        Err(error::invalid(
            "description",
            "must be at most 2000 characters",
        ))
    }
}

fn check_reference(raw: &str) -> Result<String, AppError> {
    let text = raw.trim();
    if text.chars().count() <= 80 {
        Ok(text.to_owned())
    } else {
        Err(error::invalid("reference", "must be at most 80 characters"))
    }
}

// ---------------------------------------------------------------------------------------------
// Outputs
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PayeeView {
    pub name: String,
    pub kind: PayeeKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodView {
    #[serde(serialize_with = "ser::date::serialize")]
    pub start: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub end: Date,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseView {
    pub id: Uuid,
    pub property_id: Uuid,
    pub property_name: String,
    pub category: ExpenseCategory,
    pub group: ExpenseGroup,
    #[serde(serialize_with = "ser::date::serialize")]
    pub spent_on: Date,
    pub amount_minor: i64,
    pub currency: String,
    pub payee: PayeeView,
    pub description: String,
    pub reference: String,
    pub period: Option<PeriodView>,
    pub maintenance_ticket_id: Option<Uuid>,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub created_at: OffsetDateTime,
    #[serde(serialize_with = "ser::instant::serialize")]
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpenseTotals {
    #[serde(serialize_with = "ser::date::serialize")]
    pub from: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub to: Date,
    pub by_currency: Vec<CurrencyTotals>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrencyTotals {
    pub currency: String,
    pub total_minor: i64,
    pub by_group: GroupTotals,
    pub by_category: Vec<CategoryTotal>,
    pub by_property: Vec<PropertyTotal>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct GroupTotals {
    pub bill: i64,
    pub repair: i64,
    pub supply: i64,
    pub other: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryTotal {
    pub category: ExpenseCategory,
    pub group: ExpenseGroup,
    pub total_minor: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyTotal {
    pub property_id: Uuid,
    pub property_name: String,
    pub total_minor: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_names_match_the_serde_names_and_the_groups_of_the_contract() {
        assert_eq!(ExpenseCategory::ALL.len(), 30);
        for category in ExpenseCategory::ALL {
            let wire = serde_json::to_value(category).unwrap();
            assert_eq!(
                wire,
                serde_json::Value::String(category.as_str().to_owned())
            );
            assert_eq!(ExpenseCategory::parse(category.as_str()), Some(category));
        }
        assert_eq!(ExpenseCategory::parse("vacation"), None);
        let bills = ExpenseCategory::ALL
            .into_iter()
            .filter(|c| c.group() == ExpenseGroup::Bill)
            .count();
        let repairs = ExpenseCategory::ALL
            .into_iter()
            .filter(|c| c.group() == ExpenseGroup::Repair)
            .count();
        assert_eq!((bills, repairs), (10, 14));
        assert_eq!(ExpenseCategory::Electricity.group(), ExpenseGroup::Bill);
        assert_eq!(ExpenseCategory::Linens.group(), ExpenseGroup::Supply);
        assert_eq!(ExpenseCategory::PaymentFees.group(), ExpenseGroup::Other);
    }

    #[test]
    fn a_period_is_checked_for_order_and_length() {
        let period = |start: &str, end: &str| {
            PeriodInput {
                start: start.to_owned(),
                end: end.to_owned(),
            }
            .into_period()
        };
        assert!(period("2026-10-01", "2026-10-31").is_ok());
        assert!(
            period("2026-01-01", "2027-01-02").is_ok(),
            "366 days is allowed"
        );
        assert!(
            period("2026-01-01", "2027-01-03").is_err(),
            "367 days is not"
        );
        assert!(period("2026-10-31", "2026-10-01").is_err());
        assert!(period("2026-02-30", "2026-03-01").is_err());
    }
}

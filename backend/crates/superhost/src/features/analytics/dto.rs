use serde::{Deserialize, Serialize};
use superhost_domain::dates::ser;
use time::Date;
use uuid::Uuid;

use crate::enums::PropertyKind;
use crate::error::AppError;
use crate::features::expenses::dto::{ExpenseCategory, ExpenseGroup, GroupTotals};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageView {
    pub path: String,
    pub referrer: String,
    // The caller's IP address; used only to compute the visitor hash, never stored.
    pub ip: String,
    // The caller's user agent; used for the visitor hash and the device class, never stored.
    pub user_agent: String,
    pub country: String,
    pub gpc: bool,
}

impl PageView {
    pub fn validate(&self) -> Result<(), AppError> {
        let mut fields = superhost_domain::FieldErrors::new();
        let path_len = self.path.chars().count();
        if path_len == 0 || path_len > 300 {
            fields.add("path", "must be 1-300 characters");
        }
        if self.referrer.chars().count() > 500 {
            fields.add("referrer", "must be at most 500 characters");
        }
        let ip_len = self.ip.chars().count();
        if !(2..=64).contains(&ip_len) {
            fields.add("ip", "must be 2-64 characters");
        }
        if self.user_agent.chars().count() > 400 {
            fields.add("userAgent", "must be at most 400 characters");
        }
        if self.country.chars().count() > 2 {
            fields.add("country", "must be at most 2 characters");
        }
        fields.into_result().map_err(AppError::from)
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RangeQuery {
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub from: Date,
    pub to: Date,
}

impl Window {
    #[must_use]
    pub fn days(self) -> i64 {
        (self.to - self.from).whole_days()
    }
}

// ---------------------------------------------------------------------------------------------
// Traffic
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficReport {
    #[serde(serialize_with = "ser::date::serialize")]
    pub from: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub to: Date,
    pub timezone: &'static str,
    pub totals: TrafficTotals,
    pub daily: Vec<TrafficDay>,
    pub top_pages: Vec<TopPage>,
    pub referrers: Vec<ReferrerRow>,
    pub countries: Vec<CountryRow>,
    pub devices: Vec<DeviceRow>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficTotals {
    pub visitors: i64,
    pub page_views: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficDay {
    #[serde(serialize_with = "ser::date::serialize")]
    pub date: Date,
    pub visitors: i64,
    pub page_views: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopPage {
    pub path: String,
    pub page_views: i64,
    pub visitors: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferrerRow {
    pub host: Option<String>,
    pub visitors: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CountryRow {
    pub country_code: Option<String>,
    pub visitors: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRow {
    pub device: &'static str,
    pub visitors: i64,
}

// ---------------------------------------------------------------------------------------------
// Properties
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertiesReport {
    #[serde(serialize_with = "ser::date::serialize")]
    pub from: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub to: Date,
    pub timezone: &'static str,
    pub data: Vec<PropertyRow>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyRow {
    pub property_id: Uuid,
    pub name: String,
    pub kind: PropertyKind,
    pub published: bool,
    pub views: i64,
    pub visitors: i64,
    pub booking_starts: i64,
    pub requests: i64,
    pub confirmed: i64,
    pub paid: i64,
    pub conversion_percent: f64,
}

// ---------------------------------------------------------------------------------------------
// Payments
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentsReport {
    #[serde(serialize_with = "ser::date::serialize")]
    pub from: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub to: Date,
    pub timezone: &'static str,
    pub by_currency: Vec<CurrencyTotals>,
    pub daily: Vec<PaymentDay>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrencyTotals {
    pub currency: String,
    pub successful: Amounted,
    pub failed: Counted,
    pub abandoned: Counted,
    pub pending: Counted,
    pub refunded: Amounted,
    pub net_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Amounted {
    pub count: i64,
    pub amount_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Counted {
    pub count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentDay {
    #[serde(serialize_with = "ser::date::serialize")]
    pub date: Date,
    pub currency: String,
    pub paid_minor: i64,
    pub refunded_minor: i64,
}

// ---------------------------------------------------------------------------------------------
// Operations
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationsReport {
    #[serde(serialize_with = "ser::date::serialize")]
    pub from: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub to: Date,
    pub timezone: &'static str,
    pub funnel: Funnel,
    pub requests_by_source: Vec<SourceCount>,
    pub occupancy: OccupancySummary,
    pub revenue: Vec<RevenueRow>,
    pub reviews: ReviewSummary,
    pub chat: ChatSummary,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Funnel {
    pub property_views: i64,
    pub booking_starts: i64,
    pub requests: i64,
    pub confirmed: i64,
    pub paid: i64,
    pub completed: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceCount {
    pub source: &'static str,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OccupancySummary {
    pub booked_nights: i64,
    pub available_nights: i64,
    pub percent: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RevenueRow {
    pub currency: String,
    pub paid_minor: i64,
    pub refunded_minor: i64,
    pub net_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewSummary {
    pub submitted: i64,
    pub published: i64,
    pub hidden: i64,
    pub average: Option<f64>,
    pub requests_sent: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatSummary {
    pub conversations: i64,
    pub visitor_messages: i64,
    pub staff_messages: i64,
    pub median_first_reply_minutes: Option<i64>,
    pub escalations: i64,
}

pub const TIMEZONE: &str = "Africa/Accra";

// ---------------------------------------------------------------------------------------------
// Finance (api.md §34, data-model.md §13.6)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinanceReport {
    #[serde(serialize_with = "ser::date::serialize")]
    pub from: Date,
    #[serde(serialize_with = "ser::date::serialize")]
    pub to: Date,
    pub timezone: &'static str,
    pub by_currency: Vec<FinanceCurrency>,
    pub daily: Vec<FinanceDay>,
    pub by_property: Vec<FinanceProperty>,
    pub by_category: Vec<FinanceCategory>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinanceCurrency {
    pub currency: String,
    pub collected_minor: i64,
    pub refunded_minor: i64,
    pub net_revenue_minor: i64,
    pub expenses_minor: i64,
    pub expenses_by_group: GroupTotals,
    pub net_after_costs_minor: i64,
    pub losses_minor: Losses,
    pub cancelled_after_payment: CancelledAfterPayment,
    pub missed_minor: i64,
    pub outstanding_minor: i64,
    pub payments: FinancePayments,
    pub average_booking_minor: Option<i64>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Losses {
    pub refunds: i64,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelledAfterPayment {
    pub count: i64,
    pub paid_minor: i64,
    pub kept_minor: i64,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinancePayments {
    pub successful: i64,
    pub failed: i64,
    pub abandoned: i64,
    pub pending: i64,
    pub success_rate_percent: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinanceDay {
    #[serde(serialize_with = "ser::date::serialize")]
    pub date: Date,
    pub currency: String,
    pub collected_minor: i64,
    pub refunded_minor: i64,
    pub expenses_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinanceProperty {
    pub property_id: Uuid,
    pub property_name: String,
    pub currency: String,
    pub collected_minor: i64,
    pub refunded_minor: i64,
    pub expenses_minor: i64,
    pub net_after_costs_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinanceCategory {
    pub category: ExpenseCategory,
    pub group: ExpenseGroup,
    pub currency: String,
    pub expenses_minor: i64,
}

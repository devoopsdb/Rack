use crate::i18n::{tr, Key, Lang};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    Validation,
    NotFound,
    Duplicate,
    CategoryInUse,
    RecipientInUse,
    SupplierInUse,
    InsufficientStock,
    OutOfStock,
    InvalidImage,
    FileBusy,
    DbError,
    IoError,
    SchemaFromFuture,
    Internal,
}

impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Validation => "validation",
            Self::NotFound => "not_found",
            Self::Duplicate => "duplicate",
            Self::CategoryInUse => "category_in_use",
            Self::RecipientInUse => "recipient_in_use",
            Self::SupplierInUse => "supplier_in_use",
            Self::InsufficientStock => "insufficient_stock",
            Self::OutOfStock => "out_of_stock",
            Self::InvalidImage => "invalid_image",
            Self::FileBusy => "file_busy",
            Self::DbError => "db_error",
            Self::IoError => "io_error",
            Self::SchemaFromFuture => "schema_from_future",
            Self::Internal => "internal",
        }
    }

    fn default_key(self) -> Key {
        match self {
            Self::Validation => Key::Validation,
            Self::NotFound => Key::NotFound,
            Self::Duplicate => Key::Duplicate,
            Self::CategoryInUse => Key::CategoryInUse,
            Self::RecipientInUse => Key::RecipientInUse,
            Self::SupplierInUse => Key::SupplierInUse,
            Self::InsufficientStock => Key::InsufficientStock,
            Self::OutOfStock => Key::OutOfStock,
            Self::InvalidImage => Key::InvalidImage,
            Self::FileBusy => Key::FileBusy,
            Self::DbError => Key::DbError,
            Self::IoError => Key::IoError,
            Self::SchemaFromFuture => Key::SchemaFromFuture,
            Self::Internal => Key::Internal,
        }
    }
}

#[derive(Debug, Clone, Serialize, Error)]
#[error("{message}")]
pub struct AppError {
    pub code: String,
    pub message: String,
}

impl AppError {
    pub fn of(code: ErrorCode, lang: Lang) -> Self {
        Self {
            code: code.as_str().to_string(),
            message: tr(lang, code.default_key()).to_string(),
        }
    }

    pub fn with_key(code: ErrorCode, lang: Lang, key: Key) -> Self {
        Self {
            code: code.as_str().to_string(),
            message: tr(lang, key).to_string(),
        }
    }

    pub fn validation_key(lang: Lang, key: Key) -> Self {
        Self::with_key(ErrorCode::Validation, lang, key)
    }

    pub fn validation_key1(lang: Lang, key: Key, arg: impl std::fmt::Display) -> Self {
        Self {
            code: ErrorCode::Validation.as_str().to_string(),
            message: crate::i18n::tr1(lang, key, arg),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StockStatus {
    #[default]
    InStock,
    Low,
    Out,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StockStatusFilter {
    #[default]
    All,
    InStock,
    Low,
    Out,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StockSort {
    #[default]
    NameAsc,
    NameDesc,
    StockDesc,
    StockAsc,
    Newest,
    Oldest,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StockFilter {
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub category_id: Option<i64>,
    #[serde(default)]
    pub status: StockStatusFilter,
    #[serde(default)]
    pub sort: StockSort,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StockItem {
    pub id: i64,
    pub name: String,
    pub category_id: i64,
    pub category_name: String,
    pub image_file: Option<String>,
    pub current_balance: i64,
    pub status: StockStatus,
    pub created_at: String,
    pub updated_at: String,
    pub last_supplier_name: Option<String>,
    pub last_supplier_phone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct StockSummary {
    pub item_count: i64,
    pub total_units: i64,
    pub low_stock_count: i64,
    pub out_of_stock_count: i64,
    pub low_stock_threshold: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StockListResponse {
    pub items: Vec<StockItem>,
    pub total: i64,
    pub summary: StockSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateItemInput {
    pub name: String,
    pub category_name: String,
    pub initial_quantity: i64,
    #[serde(default)]
    pub image_source_path: Option<String>,
    #[serde(default)]
    pub supplier_name: Option<String>,
    #[serde(default)]
    pub supplier_phone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateItemInput {
    pub name: String,
    pub category_name: String,
    pub current_balance: i64,
    #[serde(default)]
    pub image_source_path: Option<String>,
    #[serde(default)]
    pub remove_image: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplenishInput {
    pub item_id: i64,
    pub quantity: i64,
    pub occurred_at: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub supplier_name: Option<String>,
    #[serde(default)]
    pub supplier_phone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IssueLineInput {
    pub item_id: i64,
    pub quantity: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IssueInput {
    pub lines: Vec<IssueLineInput>,
    pub recipient_name: String,
    pub occurred_at: String,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub recipient_position: Option<String>,
    #[serde(default)]
    pub recipient_phone: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationKind {
    Inflow,
    Outflow,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OperationLine {
    pub item_id: Option<i64>,
    pub item_name: String,
    pub category_name: String,
    pub quantity: i64,
    pub supplier_name: Option<String>,
    pub supplier_phone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OperationRecord {
    pub id: i64,
    pub kind: OperationKind,
    pub occurred_at: String,
    pub recipient_name: Option<String>,
    pub recipient_position: Option<String>,
    pub recipient_phone: Option<String>,
    pub note: Option<String>,
    pub lines: Vec<OperationLine>,
    pub total_quantity: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OperationFilter {
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub kind: Option<OperationKind>,
    #[serde(default)]
    pub from_date: Option<String>,
    #[serde(default)]
    pub to_date: Option<String>,
    #[serde(default)]
    pub recipient: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OperationListResponse {
    pub items: Vec<OperationRecord>,
    pub total: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DictKind {
    Category,
    Item,
    Recipient,
    Supplier,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DictionaryRow {
    pub id: i64,
    pub name: String,
    pub usage_count: i64,
    pub created_at: String,
    pub category_name: Option<String>,
    pub position: Option<String>,
    pub contact_phone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ItemSuggestion {
    pub id: i64,
    pub name: String,
    pub category_id: i64,
    pub category_name: String,
    pub current_balance: i64,
    pub last_supplier_name: Option<String>,
    pub last_supplier_phone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecipientSuggestion {
    pub id: i64,
    pub name: String,
    pub position: Option<String>,
    pub contact_phone: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SupplierSuggestion {
    pub id: i64,
    pub name: String,
    pub contact_phone: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SettingsState {
    Ok,
    Missing,
    Invalid,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SettingsSnapshot {
    pub language: String,
    pub settings_state: SettingsState,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ReportDateRange {
    AllTime,
    Today,
    #[serde(rename = "last_7_days")]
    Last7Days,
    #[serde(rename = "last_30_days")]
    Last30Days,
    Custom {
        from_date: String,
        to_date: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct ReportKpi {
    pub stock_on_hand: i64,
    pub received_units: i64,
    pub issued_units: i64,
    pub operation_count: i64,
    pub unique_recipients: i64,
    pub out_of_stock_items: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TopItem {
    pub name: String,
    pub category_name: String,
    pub units: i64,
    pub operation_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TopRecipient {
    pub name: String,
    pub units: i64,
    pub operation_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StockByCategory {
    pub name: String,
    pub units: i64,
    pub item_count: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DynamicsGranularity {
    Day,
    Month,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DynamicsPoint {
    pub key: String,
    pub label: String,
    pub received_units: i64,
    pub issued_units: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityPoint {
    pub label: String,
    pub units: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReportPayload {
    pub kpi: ReportKpi,
    pub top_issued: Vec<TopItem>,
    pub top_received: Vec<TopItem>,
    pub top_recipients: Vec<TopRecipient>,
    pub stock_by_category: Vec<StockByCategory>,
    pub dynamics_granularity: DynamicsGranularity,
    pub dynamics: Vec<DynamicsPoint>,
    pub weekday_activity: Vec<ActivityPoint>,
    pub hour_activity: Vec<ActivityPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExportResult {
    pub file_path: String,
    pub item_rows: i64,
    pub operation_rows: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_filter_default_serializes_snake_case() {
        let filter = StockFilter::default();
        let value = serde_json::to_value(&filter).unwrap();
        assert_eq!(value["status"], "all");
        assert_eq!(value["sort"], "name_asc");
        assert!(value.get("category_id").is_some());
        assert!(value.get("search").is_some());
    }

    #[test]
    fn stock_item_serializes_snake_case_fields() {
        let item = StockItem {
            id: 1,
            name: "A5 Journal".into(),
            category_id: 2,
            category_name: "Journals".into(),
            image_file: None,
            current_balance: 10,
            status: StockStatus::InStock,
            created_at: "2026-12-16T10:00:00".into(),
            updated_at: "2026-12-16T10:00:00".into(),

            last_supplier_name: None,
            last_supplier_phone: None,
        };
        let value = serde_json::to_value(&item).unwrap();
        assert_eq!(value["category_id"], 2);
        assert_eq!(value["category_name"], "Journals");
        assert_eq!(value["current_balance"], 10);
        assert_eq!(value["status"], "in_stock");
        assert!(value.get("image_file").is_some());
        assert!(value.get("last_supplier_name").is_some());
        assert!(value.get("last_supplier_phone").is_some());
        assert!(value.get("categoryId").is_none());
    }

    #[test]
    fn suggestion_and_dictionary_rows_serialize_snake_case() {
        let item = ItemSuggestion {
            id: 1,
            name: "A5".into(),
            category_id: 2,
            category_name: "Journals".into(),
            current_balance: 4,
            last_supplier_name: Some("PaperCo".into()),
            last_supplier_phone: Some("+994 50 123 45 67".into()),
        };
        let value = serde_json::to_value(&item).unwrap();
        assert_eq!(value["category_id"], 2);
        assert_eq!(value["last_supplier_phone"], "+994 50 123 45 67");
        let row = DictionaryRow {
            id: 3,
            name: "Marketing".into(),
            usage_count: 1,
            created_at: "2026-12-16T10:00:00".into(),
            category_name: None,
            position: Some("Manager".into()),
            contact_phone: Some("+994 50 123 45 67".into()),
        };
        let value = serde_json::to_value(&row).unwrap();
        assert_eq!(value["position"], "Manager");
        assert_eq!(value["contact_phone"], "+994 50 123 45 67");
    }

    #[test]
    fn report_range_uses_tagged_enum() {
        let all = serde_json::to_value(ReportDateRange::AllTime).unwrap();
        assert_eq!(all["kind"], "all_time");
        let custom = serde_json::to_value(ReportDateRange::Custom {
            from_date: "2026-12-01".into(),
            to_date: "2026-12-16".into(),
        })
        .unwrap();
        assert_eq!(custom["kind"], "custom");
        assert_eq!(custom["from_date"], "2026-12-01");
        let parsed: ReportDateRange =
            serde_json::from_value(serde_json::json!({"kind": "last_7_days"})).unwrap();
        assert_eq!(parsed, ReportDateRange::Last7Days);
    }

    #[test]
    fn operation_record_total_quantity_is_unsigned_and_lines_keep_snapshots() {
        let record = OperationRecord {
            id: 5,
            kind: OperationKind::Outflow,
            occurred_at: "2026-12-16T10:00:00".into(),
            recipient_name: Some("Marketing".into()),
            note: None,
            lines: vec![OperationLine {
                item_id: None,
                item_name: "A5 Journal".into(),
                category_name: "Journals".into(),
                quantity: 3,
                supplier_name: Some("PaperCo".into()),
                supplier_phone: Some("+994 50 123 45 67".into()),
            }],
            total_quantity: 3,
            created_at: "2026-12-16T10:00:00".into(),
            recipient_position: Some("Manager".into()),
            recipient_phone: Some("+994 50 123 45 67".into()),
        };
        let value = serde_json::to_value(&record).unwrap();
        assert_eq!(value["total_quantity"], 3);
        assert_eq!(value["recipient_position"], "Manager");
        assert_eq!(value["recipient_phone"], "+994 50 123 45 67");
        assert_eq!(value["lines"][0]["item_id"], serde_json::Value::Null);
        assert_eq!(value["lines"][0]["item_name"], "A5 Journal");
        assert_eq!(value["lines"][0]["category_name"], "Journals");
        assert_eq!(value["lines"][0]["supplier_name"], "PaperCo");
        assert_eq!(value["lines"][0]["supplier_phone"], "+994 50 123 45 67");
        assert!(value.get("cancelled_at").is_none());
    }

    #[test]
    fn update_item_input_requires_current_balance_and_serializes_snake_case() {
        let input = UpdateItemInput {
            name: "A5 Journal".into(),
            category_name: "Journals".into(),
            current_balance: 7,
            image_source_path: None,
            remove_image: false,
        };
        let value = serde_json::to_value(&input).unwrap();
        assert_eq!(value["current_balance"], 7);
        assert_eq!(value["category_name"], "Journals");
        assert!(value.get("categoryName").is_none());
        let parsed: UpdateItemInput = serde_json::from_value(serde_json::json!({
            "name": "A5 Journal",
            "category_name": "Journals",
            "current_balance": 7
        }))
        .unwrap();
        assert_eq!(parsed.current_balance, 7);
        assert!(!parsed.remove_image);
        let missing = serde_json::from_value::<UpdateItemInput>(serde_json::json!({
            "name": "A5 Journal",
            "category_name": "Journals"
        }));
        assert!(missing.is_err());
        let non_integer = serde_json::from_value::<UpdateItemInput>(serde_json::json!({
            "name": "A5 Journal",
            "category_name": "Journals",
            "current_balance": 1.5
        }));
        assert!(non_integer.is_err());
    }

    #[test]
    fn error_serializes_code_and_localized_message() {
        let err = AppError::of(ErrorCode::OutOfStock, Lang::Ru);
        let value = serde_json::to_value(&err).unwrap();
        assert_eq!(value["code"], "out_of_stock");
        assert_eq!(value["message"], "Товара нет в наличии");
        let supplier_err = AppError::of(ErrorCode::SupplierInUse, Lang::En);
        let value = serde_json::to_value(&supplier_err).unwrap();
        assert_eq!(value["code"], "supplier_in_use");
        assert_eq!(value["message"], "Supplier is in use and cannot be deleted");
    }

    #[test]
    fn dict_kind_and_settings_serialize_expected_values() {
        assert_eq!(
            serde_json::to_value(DictKind::Recipient).unwrap(),
            "recipient"
        );
        assert_eq!(serde_json::to_value(DictKind::Item).unwrap(), "item");
        assert_eq!(
            serde_json::to_value(DictKind::Supplier).unwrap(),
            "supplier"
        );
        assert_eq!(ErrorCode::SupplierInUse.as_str(), "supplier_in_use");
        let snapshot = SettingsSnapshot {
            language: "az".into(),
            settings_state: SettingsState::Missing,
        };
        let value = serde_json::to_value(&snapshot).unwrap();
        assert_eq!(value["settings_state"], "missing");
    }
}

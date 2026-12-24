export type StockStatus = "in_stock" | "low" | "out";
export type StockStatusFilter = "all" | "in_stock" | "low" | "out";
export type StockSort =
  | "name_asc"
  | "name_desc"
  | "stock_desc"
  | "stock_asc"
  | "newest"
  | "oldest";

export interface StockFilter {
  search?: string;
  category_id?: number;
  status: StockStatusFilter;
  sort: StockSort;
}

export interface StockItem {
  id: number;
  name: string;
  category_id: number;
  category_name: string;
  image_file: string | null;
  current_balance: number;
  status: StockStatus;
  created_at: string;
  updated_at: string;
  last_supplier_name: string | null;
  last_supplier_phone: string | null;
}

export interface StockSummary {
  item_count: number;
  total_units: number;
  low_stock_count: number;
  out_of_stock_count: number;
  low_stock_threshold: number;
}

export interface StockListResponse {
  items: StockItem[];
  total: number;
  summary: StockSummary;
}

export interface CreateItemInput {
  name: string;
  category_name: string;
  initial_quantity: number;
  image_source_path?: string | null;
  supplier_name?: string | null;
  supplier_phone?: string | null;
}

export interface UpdateItemInput {
  name: string;
  category_name: string;
  current_balance: number;
  image_source_path?: string | null;
  remove_image: boolean;
}

export interface ReplenishInput {
  item_id: number;
  quantity: number;
  occurred_at: string;
  note?: string | null;
  supplier_name?: string | null;
  supplier_phone?: string | null;
}

export interface IssueLineInput {
  item_id: number;
  quantity: number;
}

export interface IssueInput {
  lines: IssueLineInput[];
  recipient_name: string;
  occurred_at: string;
  note?: string | null;
  recipient_position?: string | null;
  recipient_phone?: string | null;
}

export type OperationKind = "inflow" | "outflow";

export interface OperationLine {
  item_id: number | null;
  item_name: string;
  category_name: string;
  quantity: number;
  supplier_name: string | null;
  supplier_phone: string | null;
}

export interface OperationRecord {
  id: number;
  kind: OperationKind;
  occurred_at: string;
  recipient_name: string | null;
  recipient_position: string | null;
  recipient_phone: string | null;
  note: string | null;
  lines: OperationLine[];
  total_quantity: number;
  created_at: string;
}

export interface OperationFilter {
  search?: string;
  kind?: OperationKind;
  from_date?: string;
  to_date?: string;
  recipient?: string;
  limit?: number;
  offset?: number;
}

export interface OperationListResponse {
  items: OperationRecord[];
  total: number;
}

export type DictKind = "category" | "item" | "recipient" | "supplier";

export interface DictionaryRow {
  id: number;
  name: string;
  usage_count: number;
  created_at: string;
  category_name: string | null;
  position: string | null;
  contact_phone: string | null;
}

export interface ItemSuggestion {
  id: number;
  name: string;
  category_id: number;
  category_name: string;
  current_balance: number;
  last_supplier_name: string | null;
  last_supplier_phone: string | null;
}

export interface RecipientSuggestion {
  id: number;
  name: string;
  position: string | null;
  contact_phone: string | null;
}

export interface SupplierSuggestion {
  id: number;
  name: string;
  contact_phone: string | null;
}

export type SettingsState = "ok" | "missing" | "invalid";

export interface SettingsSnapshot {
  language: string;
  settings_state: SettingsState;
}

export type ReportDateRange =
  | { kind: "all_time" }
  | { kind: "today" }
  | { kind: "last_7_days" }
  | { kind: "last_30_days" }
  | { kind: "custom"; from_date: string; to_date: string };

export interface ReportKpi {
  stock_on_hand: number;
  received_units: number;
  issued_units: number;
  operation_count: number;
  unique_recipients: number;
  out_of_stock_items: number;
}

export interface TopItem {
  name: string;
  category_name: string;
  units: number;
  operation_count: number;
}

export interface TopRecipient {
  name: string;
  units: number;
  operation_count: number;
}

export interface StockByCategory {
  name: string;
  units: number;
  item_count: number;
}

export interface DynamicsPoint {
  key: string;
  label: string;
  received_units: number;
  issued_units: number;
}

export interface ActivityPoint {
  label: string;
  units: number;
}

export interface ReportPayload {
  kpi: ReportKpi;
  top_issued: TopItem[];
  top_received: TopItem[];
  top_recipients: TopRecipient[];
  stock_by_category: StockByCategory[];
  dynamics_granularity: "day" | "month";
  dynamics: DynamicsPoint[];
  weekday_activity: ActivityPoint[];
  hour_activity: ActivityPoint[];
}

export interface ExportResult {
  file_path: string;
  item_rows: number;
  operation_rows: number;
}

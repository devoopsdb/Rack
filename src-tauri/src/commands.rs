use crate::db::{self, AppState};
use crate::dictionaries;
use crate::export;
use crate::i18n::Lang;
use crate::images;
use crate::models::{
    AppError, CreateItemInput, DictKind, DictionaryRow, ErrorCode, ExportResult, IssueInput,
    ItemSuggestion, OperationFilter, OperationListResponse, OperationRecord, RecipientSuggestion,
    ReplenishInput, ReportDateRange, ReportPayload, SettingsSnapshot, StockFilter, StockItem,
    StockListResponse, SupplierSuggestion, UpdateItemInput,
};
use crate::queries;
use crate::report;
use crate::settings;
use std::path::PathBuf;
use tauri::State;

async fn blocking<T, F>(lang: Lang, work: F) -> Result<T, AppError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, AppError> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| AppError::of(ErrorCode::Internal, lang))?
}

fn lock_error(lang: Lang) -> AppError {
    AppError::of(ErrorCode::Internal, lang)
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<SettingsSnapshot, AppError> {
    let config_dir = state.paths.config_dir.clone();
    blocking(Lang::Az, move || Ok(settings::read_snapshot(&config_dir))).await
}

#[tauri::command]
pub async fn set_language(
    state: State<'_, AppState>,
    language: String,
) -> Result<SettingsSnapshot, AppError> {
    let lang_lock = state.lang.clone();
    let config_dir = state.paths.config_dir.clone();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        settings::set_language_in_state(&lang_lock, &config_dir, &language)
    })
    .await
}

#[tauri::command]
pub async fn backup_database(state: State<'_, AppState>) -> Result<String, AppError> {
    let db = state.db.clone();
    let data_dir = state.paths.data_dir.clone();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let conn = db.lock().map_err(|_| lock_error(lang))?;
        db::create_backup(&conn, &data_dir, lang)
    })
    .await
}

#[tauri::command]
pub async fn list_stock(
    state: State<'_, AppState>,
    filter: StockFilter,
) -> Result<StockListResponse, AppError> {
    let db = state.db.clone();
    let images_dir = state.paths.images_dir();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let conn = db.lock().map_err(|_| lock_error(lang))?;
        queries::list_stock(&conn, &filter, &images_dir, lang)
    })
    .await
}

#[tauri::command]
pub async fn create_item(
    state: State<'_, AppState>,
    input: CreateItemInput,
) -> Result<StockItem, AppError> {
    let db = state.db.clone();
    let images_dir = state.paths.images_dir();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let mut conn = db.lock().map_err(|_| lock_error(lang))?;
        queries::create_item(&mut conn, input, &images_dir, lang)
    })
    .await
}

#[tauri::command]
pub async fn update_item(
    state: State<'_, AppState>,
    id: i64,
    input: UpdateItemInput,
) -> Result<StockItem, AppError> {
    let db = state.db.clone();
    let images_dir = state.paths.images_dir();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let mut conn = db.lock().map_err(|_| lock_error(lang))?;
        queries::update_item(&mut conn, id, input, &images_dir, lang)
    })
    .await
}

#[tauri::command]
pub async fn delete_item(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    let db = state.db.clone();
    let images_dir = state.paths.images_dir();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let mut conn = db.lock().map_err(|_| lock_error(lang))?;
        queries::delete_item(&mut conn, id, &images_dir, lang)
    })
    .await
}

#[tauri::command]
pub async fn preview_image(
    state: State<'_, AppState>,
    source_path: String,
) -> Result<String, AppError> {
    let lang = settings::current_lang(&state.lang);
    let path = PathBuf::from(source_path);
    blocking(lang, move || images::preview_image(&path, lang)).await
}

#[tauri::command]
pub async fn replenish_item(
    state: State<'_, AppState>,
    input: ReplenishInput,
) -> Result<OperationRecord, AppError> {
    let db = state.db.clone();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let mut conn = db.lock().map_err(|_| lock_error(lang))?;
        queries::replenish_item(&mut conn, input, lang)
    })
    .await
}

#[tauri::command]
pub async fn issue_items(
    state: State<'_, AppState>,
    input: IssueInput,
) -> Result<OperationRecord, AppError> {
    let db = state.db.clone();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let mut conn = db.lock().map_err(|_| lock_error(lang))?;
        queries::issue_items(&mut conn, input, lang)
    })
    .await
}

#[tauri::command]
pub async fn cancel_operation(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    let db = state.db.clone();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let mut conn = db.lock().map_err(|_| lock_error(lang))?;
        queries::cancel_operation(&mut conn, id, lang)
    })
    .await
}

#[tauri::command]
pub async fn list_operations(
    state: State<'_, AppState>,
    filter: OperationFilter,
) -> Result<OperationListResponse, AppError> {
    let db = state.db.clone();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let conn = db.lock().map_err(|_| lock_error(lang))?;
        queries::list_operations(&conn, &filter, lang)
    })
    .await
}

#[tauri::command]
pub async fn search_dictionary(
    state: State<'_, AppState>,
    kind: DictKind,
    query: String,
) -> Result<Vec<String>, AppError> {
    let db = state.db.clone();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let conn = db.lock().map_err(|_| lock_error(lang))?;
        dictionaries::search_dictionary(&conn, kind, &query, lang)
    })
    .await
}

#[tauri::command]
pub async fn search_items(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<ItemSuggestion>, AppError> {
    let db = state.db.clone();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let conn = db.lock().map_err(|_| lock_error(lang))?;
        dictionaries::search_items(&conn, &query, lang)
    })
    .await
}

#[tauri::command]
pub async fn search_recipients(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<RecipientSuggestion>, AppError> {
    let db = state.db.clone();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let conn = db.lock().map_err(|_| lock_error(lang))?;
        dictionaries::search_recipients(&conn, &query, lang)
    })
    .await
}

#[tauri::command]
pub async fn search_suppliers(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<SupplierSuggestion>, AppError> {
    let db = state.db.clone();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let conn = db.lock().map_err(|_| lock_error(lang))?;
        dictionaries::search_suppliers(&conn, &query, lang)
    })
    .await
}

#[tauri::command]
pub async fn search_positions(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<String>, AppError> {
    let db = state.db.clone();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let conn = db.lock().map_err(|_| lock_error(lang))?;
        dictionaries::search_positions(&conn, &query, lang)
    })
    .await
}

#[tauri::command]
pub async fn list_dictionary(
    state: State<'_, AppState>,
    kind: DictKind,
) -> Result<Vec<DictionaryRow>, AppError> {
    let db = state.db.clone();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let conn = db.lock().map_err(|_| lock_error(lang))?;
        dictionaries::list_dictionary(&conn, kind, lang)
    })
    .await
}

#[tauri::command]
pub async fn rename_dictionary_entry(
    state: State<'_, AppState>,
    kind: DictKind,
    id: i64,
    name: String,
) -> Result<DictionaryRow, AppError> {
    let db = state.db.clone();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let conn = db.lock().map_err(|_| lock_error(lang))?;
        dictionaries::rename_dictionary_entry(&conn, kind, id, &name, lang)
    })
    .await
}

#[tauri::command]
pub async fn delete_dictionary_entry(
    state: State<'_, AppState>,
    kind: DictKind,
    id: i64,
) -> Result<(), AppError> {
    let db = state.db.clone();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let conn = db.lock().map_err(|_| lock_error(lang))?;
        dictionaries::delete_dictionary_entry(&conn, kind, id, lang)
    })
    .await
}

#[tauri::command]
pub async fn get_report(
    state: State<'_, AppState>,
    range: ReportDateRange,
) -> Result<ReportPayload, AppError> {
    let db = state.db.clone();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let conn = db.lock().map_err(|_| lock_error(lang))?;
        report::get_report(&conn, &range, lang)
    })
    .await
}

#[tauri::command]
pub async fn export_excel(
    state: State<'_, AppState>,
    range: ReportDateRange,
    file_path: String,
) -> Result<ExportResult, AppError> {
    let db = state.db.clone();
    let lang = settings::current_lang(&state.lang);
    blocking(lang, move || {
        let conn = db.lock().map_err(|_| lock_error(lang))?;
        export::export_excel(&conn, &range, &file_path, lang)
    })
    .await
}

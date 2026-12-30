use tauri::State;

use crate::error::AppResult;
use crate::services::search_service::{self, SearchResultItem};
use crate::AppState;

/// 全局搜索：在待办、周期任务、子项、问题跟进与想法清单中按字面匹配并排序返回
#[tauri::command]
pub fn search_all(state: State<'_, AppState>, query: String) -> AppResult<Vec<SearchResultItem>> {
    search_service::search_all(&state, &query)
}

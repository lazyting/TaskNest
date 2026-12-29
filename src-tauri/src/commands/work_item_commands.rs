use tauri::{AppHandle, Emitter, State};

use crate::error::AppResult;
use crate::models::task::Task;
use crate::models::work_item::{
    ConvertWorkItemInput, CreateWorkItemInput, UpdateWorkItemInput, WorkItem, WorkItemFilter,
    WorkItemTaskDraft,
};
use crate::services::work_item_service;
use crate::AppState;

/// 新建问题 / 需求清单条目
#[tauri::command]
pub fn create_work_item(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateWorkItemInput,
) -> AppResult<WorkItem> {
    let item = work_item_service::create_work_item(&state, input)?;
    let _ = app.emit(
        "work_item:created",
        serde_json::json!({ "itemId": item.id, "kind": item.kind }),
    );
    Ok(item)
}

/// 修改问题 / 需求清单条目
#[tauri::command]
pub fn update_work_item(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateWorkItemInput,
) -> AppResult<WorkItem> {
    let item = work_item_service::update_work_item(&state, input)?;
    let _ = app.emit(
        "work_item:updated",
        serde_json::json!({ "itemId": item.id, "kind": item.kind }),
    );
    Ok(item)
}

/// 删除问题 / 需求清单条目
#[tauri::command]
pub fn delete_work_item(app: AppHandle, state: State<'_, AppState>, id: i64) -> AppResult<()> {
    let item = work_item_service::delete_work_item(&state, id)?;
    let _ = app.emit(
        "work_item:deleted",
        serde_json::json!({ "itemId": item.id, "kind": item.kind }),
    );
    Ok(())
}

/// 读取单条清单条目
#[tauri::command]
pub fn get_work_item(state: State<'_, AppState>, id: i64) -> AppResult<WorkItem> {
    let conn = state.conn()?;
    work_item_service::get_work_item(&conn, id)
}

/// 查询清单列表（支持按类型 / 状态 / 优先级 / 关键词筛选）
#[tauri::command]
pub fn list_work_items(
    state: State<'_, AppState>,
    filter: Option<WorkItemFilter>,
) -> AppResult<Vec<WorkItem>> {
    let conn = state.conn()?;
    work_item_service::list_work_items(&conn, filter)
}

/// 读取清单条目转待办的预填草稿（标题、描述沿用条目，子项由描述中的列表行解析）
#[tauri::command]
pub fn get_work_item_task_draft(state: State<'_, AppState>, id: i64) -> AppResult<WorkItemTaskDraft> {
    let conn = state.conn()?;
    work_item_service::get_work_item_task_draft(&conn, id)
}

/// 将清单条目转为普通待办并建立关联（不改变条目状态；一条条目可转多条待办）
#[tauri::command]
pub fn convert_work_item_to_task(
    app: AppHandle,
    state: State<'_, AppState>,
    input: ConvertWorkItemInput,
) -> AppResult<Task> {
    let item = {
        let conn = state.conn()?;
        work_item_service::get_work_item(&conn, input.work_item_id)?
    };
    let task = work_item_service::convert_work_item_to_task(&state, input)?;
    let _ = app.emit("task:created", serde_json::json!({ "taskId": task.id }));
    let _ = app.emit(
        "work_item:updated",
        serde_json::json!({ "itemId": item.id, "kind": item.kind }),
    );
    Ok(task)
}

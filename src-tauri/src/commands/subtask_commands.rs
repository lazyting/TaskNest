use tauri::{AppHandle, Emitter, State};

use crate::error::AppResult;
use crate::models::subtask::{Subtask, SubtaskUpdateResult, UpdateSubtaskInput};
use crate::services::subtask_service;
use crate::AppState;

/// 查询某个待办（普通任务）的全部子项
#[tauri::command]
pub fn list_subtasks(state: State<'_, AppState>, task_id: i64) -> AppResult<Vec<Subtask>> {
    let conn = state.conn()?;
    subtask_service::list_subtasks(&conn, task_id)
}

/// 为待办追加一个子项
#[tauri::command]
pub fn create_subtask(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: i64,
    title: String,
) -> AppResult<Subtask> {
    let subtask = subtask_service::create_subtask(&state, task_id, title)?;
    let _ = app.emit(
        "task:updated",
        serde_json::json!({ "taskId": subtask.task_id, "occurrenceId": subtask.occurrence_id }),
    );
    Ok(subtask)
}

/// 修改子项标题和 / 或完成状态（勾选全部子项会自动完成父任务；取消勾选会重新打开已完成任务）
#[tauri::command]
pub fn update_subtask(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateSubtaskInput,
) -> AppResult<SubtaskUpdateResult> {
    let result = subtask_service::update_subtask(&state, input)?;
    let event = if result.completed_parent {
        "task:completed"
    } else {
        "task:updated"
    };
    let _ = app.emit(
        event,
        serde_json::json!({ "taskId": result.task_id, "occurrenceId": result.occurrence_id }),
    );
    Ok(result)
}

/// 删除子项
#[tauri::command]
pub fn delete_subtask(app: AppHandle, state: State<'_, AppState>, id: i64) -> AppResult<()> {
    let subtask = subtask_service::delete_subtask(&state, id)?;
    let _ = app.emit(
        "task:updated",
        serde_json::json!({ "taskId": subtask.task_id, "occurrenceId": subtask.occurrence_id }),
    );
    Ok(())
}

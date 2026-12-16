use tauri::{AppHandle, Emitter, State};

use crate::error::AppResult;
use crate::models::occurrence::RepeatStatistics;
use crate::models::task::{CreateRepeatTaskInput, Task, UpdateRepeatRuleInput};
use crate::services::repeat_service;
use crate::AppState;

/// 创建周期任务（并补齐从开始日期到今天的执行记录）
#[tauri::command]
pub fn create_repeat_task(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateRepeatTaskInput,
) -> AppResult<Task> {
    let task = repeat_service::create_repeat_task(&state, input)?;
    let _ = app.emit("task:created", serde_json::json!({ "taskId": task.id }));
    Ok(task)
}

/// 修改周期规则（只影响未来记录，不改变历史记录）
#[tauri::command]
pub fn update_repeat_rule(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateRepeatRuleInput,
) -> AppResult<Task> {
    let task = repeat_service::update_repeat_rule(&state, input)?;
    let _ = app.emit("task:updated", serde_json::json!({ "taskId": task.id }));
    Ok(task)
}

/// 暂停周期任务（暂停期间不生成新记录，保留历史记录）
#[tauri::command]
pub fn pause_repeat_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<Task> {
    let task = repeat_service::pause_task(&state, id)?;
    let _ = app.emit("task:updated", serde_json::json!({ "taskId": task.id }));
    Ok(task)
}

/// 恢复周期任务
#[tauri::command]
pub fn resume_repeat_task(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<Task> {
    let task = repeat_service::resume_task(&state, id)?;
    let _ = app.emit("task:updated", serde_json::json!({ "taskId": task.id }));
    Ok(task)
}

/// 补齐执行记录（不传 task_id 则补齐全部启用的周期任务），返回新增记录数
#[tauri::command]
pub fn generate_occurrences(
    app: AppHandle,
    state: State<'_, AppState>,
    task_id: Option<i64>,
) -> AppResult<i64> {
    let inserted = repeat_service::generate_occurrences(&state, task_id)?;
    if inserted > 0 {
        let _ = app.emit(
            "task:updated",
            serde_json::json!({ "taskId": task_id, "generated": inserted }),
        );
    }
    Ok(inserted)
}

/// 查询周期任务统计
#[tauri::command]
pub fn get_repeat_statistics(
    state: State<'_, AppState>,
    task_id: i64,
) -> AppResult<RepeatStatistics> {
    repeat_service::get_repeat_statistics(&state, task_id)
}

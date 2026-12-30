use tauri::{AppHandle, Emitter, State};

use crate::error::AppResult;
use crate::models::occurrence::{
    DaySummary, HistoryFilter, OccurrenceDto, ReopenTaskInput, TaskScheduleLog, TodayTasksDto,
};
use crate::models::task::{CreateTaskInput, Task, TaskFilter, TaskSummary, UpdateTaskInput};
use crate::services::task_service;
use crate::AppState;

/// 创建普通待办
#[tauri::command]
pub fn create_task(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CreateTaskInput,
) -> AppResult<Task> {
    let task = task_service::create_task(&state, input)?;
    let _ = app.emit("task:created", serde_json::json!({ "taskId": task.id }));
    Ok(task)
}

/// 修改任务
#[tauri::command]
pub fn update_task(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateTaskInput,
) -> AppResult<Task> {
    let task = task_service::update_task(&state, input)?;
    let _ = app.emit("task:updated", serde_json::json!({ "taskId": task.id }));
    Ok(task)
}

/// 删除任务（级联删除其执行记录）
#[tauri::command]
pub fn delete_task(app: AppHandle, state: State<'_, AppState>, id: i64) -> AppResult<()> {
    task_service::delete_task(&state, id)?;
    let _ = app.emit("task:deleted", serde_json::json!({ "taskId": id }));
    Ok(())
}

/// 读取单个任务
#[tauri::command]
pub fn get_task(state: State<'_, AppState>, id: i64) -> AppResult<Task> {
    let conn = state.conn()?;
    task_service::get_task_by_id(&conn, id)
}

/// 查询任务列表（支持按状态 / 类型 / 关键词筛选）
#[tauri::command]
pub fn get_tasks(
    state: State<'_, AppState>,
    filter: Option<TaskFilter>,
) -> AppResult<Vec<TaskSummary>> {
    task_service::get_tasks(&state, filter)
}

/// 查询今日任务（包含今日进度与逾期的历史未完成待办）
#[tauri::command]
pub fn get_today_tasks(state: State<'_, AppState>) -> AppResult<TodayTasksDto> {
    task_service::get_today_tasks(&state)
}

/// 完成执行记录（记录实际完成时间）
#[tauri::command]
pub fn complete_occurrence(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<OccurrenceDto> {
    let occ = task_service::complete_occurrence(&state, id)?;
    let _ = app.emit(
        "task:completed",
        serde_json::json!({ "occurrenceId": occ.id, "taskId": occ.task_id }),
    );
    Ok(occ)
}

/// 取消完成 / 恢复为待办
#[tauri::command]
pub fn undo_occurrence(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<OccurrenceDto> {
    let occ = task_service::undo_occurrence(&state, id)?;
    let _ = app.emit(
        "task:updated",
        serde_json::json!({ "occurrenceId": occ.id, "taskId": occ.task_id }),
    );
    Ok(occ)
}

/// 取消任务
#[tauri::command]
pub fn cancel_occurrence(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<OccurrenceDto> {
    let occ = task_service::cancel_occurrence(&state, id)?;
    let _ = app.emit(
        "task:updated",
        serde_json::json!({ "occurrenceId": occ.id, "taskId": occ.task_id }),
    );
    Ok(occ)
}

/// 查询历史记录
#[tauri::command]
pub fn get_task_history(
    state: State<'_, AppState>,
    filter: Option<HistoryFilter>,
) -> AppResult<Vec<OccurrenceDto>> {
    task_service::get_task_history(&state, filter)
}

/// 按月查询每天的完成汇总（日历视图）
#[tauri::command]
pub fn get_calendar_summary(
    state: State<'_, AppState>,
    year: i32,
    month: u32,
) -> AppResult<Vec<DaySummary>> {
    task_service::get_calendar_summary(&state, year, month)
}

/// 查询指定日期的全部执行记录
#[tauri::command]
pub fn get_occurrences_by_date(
    state: State<'_, AppState>,
    date: String,
) -> AppResult<Vec<OccurrenceDto>> {
    task_service::get_occurrences_by_date(&state, &date)
}

/// 手动开始（标记进行中）：仅普通待办的待办状态可用
#[tauri::command]
pub fn start_occurrence(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<OccurrenceDto> {
    let occ = task_service::start_occurrence(&state, id)?;
    let _ = app.emit(
        "task:updated",
        serde_json::json!({ "occurrenceId": occ.id, "taskId": occ.task_id }),
    );
    Ok(occ)
}

/// 暂停（退出进行中）：清空开始时间，回到普通待办
#[tauri::command]
pub fn pause_occurrence(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<OccurrenceDto> {
    let occ = task_service::pause_occurrence(&state, id)?;
    let _ = app.emit(
        "task:updated",
        serde_json::json!({ "occurrenceId": occ.id, "taskId": occ.task_id }),
    );
    Ok(occ)
}

/// 逾期进行中的待办重开并另选时间：清空原截止时间、回到待办并记录改期轨迹
#[tauri::command]
pub fn reopen_task(
    app: AppHandle,
    state: State<'_, AppState>,
    input: ReopenTaskInput,
) -> AppResult<OccurrenceDto> {
    let occ = task_service::reopen_task(&state, input)?;
    let _ = app.emit(
        "task:updated",
        serde_json::json!({ "occurrenceId": occ.id, "taskId": occ.task_id }),
    );
    Ok(occ)
}

/// 查询所有手动进行中的普通待办（不受计划日期限制）
#[tauri::command]
pub fn list_in_progress_tasks(state: State<'_, AppState>) -> AppResult<Vec<OccurrenceDto>> {
    task_service::list_in_progress_tasks(&state)
}

/// 查询任务的改期轨迹（重开改期记录，最新的在前）
#[tauri::command]
pub fn get_task_schedule_logs(
    state: State<'_, AppState>,
    task_id: i64,
) -> AppResult<Vec<TaskScheduleLog>> {
    task_service::get_task_schedule_logs(&state, task_id)
}

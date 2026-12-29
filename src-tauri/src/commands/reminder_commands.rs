use tauri::{AppHandle, Emitter, State};

use crate::error::AppResult;
use crate::services::reminder_service::{self, PendingBatch, ReminderQueue};
use crate::AppState;

/// 读取当前待处理的提醒快照（桌面组件挂载时调用）
#[tauri::command]
pub fn get_pending_reminders(queue: State<'_, ReminderQueue>) -> PendingBatch {
    queue.snapshot()
}

/// 完成提醒对应的任务并从队列移除（测试提醒只出队）
#[tauri::command]
pub async fn complete_reminder(
    app: AppHandle,
    state: State<'_, AppState>,
    queue: State<'_, ReminderQueue>,
    task_id: i64,
    plan_date: String,
) -> AppResult<PendingBatch> {
    if task_id > 0 {
        reminder_service::complete_reminder(&state, task_id, &plan_date)?;
        let _ = app.emit("task:completed", serde_json::json!({ "taskId": task_id }));
    }
    let (_, batch) = queue.remove(task_id, &plan_date);
    Ok(batch)
}

/// 稍后提醒：记录 snooze_until 并从队列移除（测试提醒只出队）
#[tauri::command]
pub async fn snooze_reminder(
    state: State<'_, AppState>,
    queue: State<'_, ReminderQueue>,
    task_id: i64,
    plan_date: String,
    minutes: u32,
) -> AppResult<PendingBatch> {
    if task_id > 0 {
        reminder_service::snooze(&state, task_id, &plan_date, minutes)?;
    }
    let (_, batch) = queue.remove(task_id, &plan_date);
    Ok(batch)
}

/// 忽略单条提醒
#[tauri::command]
pub async fn dismiss_reminder(
    queue: State<'_, ReminderQueue>,
    task_id: i64,
    plan_date: String,
) -> AppResult<PendingBatch> {
    let (_, batch) = queue.remove(task_id, &plan_date);
    Ok(batch)
}

/// 忽略全部提醒（桌面组件保持打开，由用户自行隐藏）
#[tauri::command]
pub async fn dismiss_all_reminders(queue: State<'_, ReminderQueue>) -> AppResult<PendingBatch> {
    Ok(queue.clear())
}

/// 发送测试提醒（不写入任务数据）
#[tauri::command]
pub async fn send_test_reminder(app: AppHandle) -> AppResult<PendingBatch> {
    reminder_service::send_test_reminder(&app)
}

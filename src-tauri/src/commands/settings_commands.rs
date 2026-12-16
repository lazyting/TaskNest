use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;

use crate::error::AppResult;
use crate::models::settings::{AppSettings, BackupInfo, SettingsPatch};
use crate::services::settings_service;
use crate::AppState;

/// 向所有窗口广播设置变化事件（两个窗口共享主题与锁定状态）
pub fn emit_settings_events(app: &AppHandle, settings: &AppSettings) {
    let _ = app.emit("settings:changed", settings);
    let _ = app.emit("theme:changed", settings.theme.clone());
    let _ = app.emit("lock:changed", settings.locked);
}

/// 读取全部设置（开机启动状态以系统实际状态为准）
#[tauri::command]
pub fn get_app_settings(app: AppHandle, state: State<'_, AppState>) -> AppResult<AppSettings> {
    let mut settings = {
        let conn = state.conn()?;
        settings_service::load_settings(&conn)?
    };
    if let Ok(enabled) = app.autolaunch().is_enabled() {
        settings.autostart = enabled;
    }
    Ok(settings)
}

/// 保存设置（局部更新）
#[tauri::command]
pub async fn save_app_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    patch: SettingsPatch,
) -> AppResult<AppSettings> {
    let settings = settings_service::apply_patch(&state, &app, patch)?;
    // 置顶状态同步到已创建的悬浮组件窗口
    if let Some(window) = app.get_webview_window("widget") {
        let _ = window.set_always_on_top(settings.always_on_top);
    }
    emit_settings_events(&app, &settings);
    Ok(settings)
}

/// 手动备份数据库
#[tauri::command]
pub async fn backup_database(state: State<'_, AppState>) -> AppResult<BackupInfo> {
    settings_service::create_backup(&state)
}

/// 从备份文件恢复数据库（覆盖当前全部任务、记录与设置）
#[tauri::command]
pub async fn restore_database(
    app: AppHandle,
    state: State<'_, AppState>,
    backup_path: String,
) -> AppResult<AppSettings> {
    let mut settings = settings_service::restore_from_backup(&state, &backup_path)?;
    if let Ok(enabled) = app.autolaunch().is_enabled() {
        settings.autostart = enabled;
    }
    emit_settings_events(&app, &settings);
    // 通知两个窗口重新加载任务数据
    let _ = app.emit("task:updated", serde_json::json!({ "restored": true }));
    Ok(settings)
}

/// 备份文件列表
#[tauri::command]
pub fn list_backups(state: State<'_, AppState>) -> AppResult<Vec<BackupInfo>> {
    settings_service::list_backups(&state)
}

/// 获取当前数据库文件路径
#[tauri::command]
pub fn get_database_path(state: State<'_, AppState>) -> String {
    state.db_path.to_string_lossy().to_string()
}

/// 退出程序（关闭主窗口只是隐藏到托盘，这里才是真正退出）
#[tauri::command]
pub fn exit_app(app: AppHandle) -> AppResult<()> {
    app.exit(0);
    Ok(())
}

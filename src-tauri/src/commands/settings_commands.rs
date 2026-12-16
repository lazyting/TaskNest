use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;

use crate::error::AppResult;
use crate::models::settings::{AppSettings, SettingsPatch};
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

/// 获取数据目录（程序所在目录 = 安装时用户选择的安装目录，todo.db 保存在其中）
#[tauri::command]
pub fn get_data_dir(state: State<'_, AppState>) -> String {
    state
        .db_path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// 退出程序（关闭主窗口只是隐藏到托盘，这里才是真正退出）
#[tauri::command]
pub fn exit_app(app: AppHandle) -> AppResult<()> {
    app.exit(0);
    Ok(())
}

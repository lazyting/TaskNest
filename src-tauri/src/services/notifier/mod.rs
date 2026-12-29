use tauri::AppHandle;

use crate::error::AppResult;

pub struct SystemNotice {
    pub title: String,
    pub body: String,
}

pub fn send_system(app: &AppHandle, notice: &SystemNotice) -> AppResult<()> {
    platform::send(app, notice)
}

#[cfg(target_os = "windows")]
mod platform {
    use tauri_plugin_notification::NotificationExt;

    use super::*;
    use crate::error::AppError;

    pub fn send(app: &AppHandle, notice: &SystemNotice) -> AppResult<()> {
        app.notification()
            .builder()
            .title(&notice.title)
            .body(&notice.body)
            .show()
            .map_err(|e| AppError::System(format!("发送系统通知失败：{e}")))
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod platform {
    use super::*;
    use crate::error::AppError;

    pub fn send(_app: &AppHandle, _notice: &SystemNotice) -> AppResult<()> {
        Err(AppError::System("当前平台暂未接入系统通知".into()))
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
mod platform {
    use super::*;
    use crate::error::AppError;

    pub fn send(_app: &AppHandle, _notice: &SystemNotice) -> AppResult<()> {
        Err(AppError::System("当前平台暂未接入系统通知".into()))
    }
}

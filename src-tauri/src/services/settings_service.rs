use rusqlite::Connection;
use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

use crate::error::{AppError, AppResult};
use crate::models::settings::{
    AppSettings, SettingsPatch, DEFAULT_OPACITY, DEFAULT_THEME, DEFAULT_WINDOW_HEIGHT,
    DEFAULT_WINDOW_WIDTH, MAX_OPACITY, MIN_OPACITY, VALID_THEMES,
};
use crate::AppState;

// ---------------------------------------------------------------------------
// app_settings 表的基础读写
// ---------------------------------------------------------------------------

fn bool_str(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

pub fn get_raw(conn: &Connection, key: &str) -> AppResult<Option<String>> {
    let mut stmt = conn.prepare_cached("SELECT value FROM app_settings WHERE key = ?1")?;
    let mut rows = stmt.query([key])?;
    match rows.next()? {
        Some(row) => {
            let value: String = row.get(0)?;
            Ok(Some(value))
        }
        None => Ok(None),
    }
}

pub fn set_raw(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO app_settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        rusqlite::params![key, value],
    )?;
    Ok(())
}

fn get_bool(conn: &Connection, key: &str, default: bool) -> AppResult<bool> {
    Ok(get_raw(conn, key)?
        .map(|v| v == "true" || v == "1")
        .unwrap_or(default))
}

fn get_f64(conn: &Connection, key: &str, default: f64) -> AppResult<f64> {
    Ok(get_raw(conn, key)?
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(default))
}

fn get_opt_f64(conn: &Connection, key: &str) -> AppResult<Option<f64>> {
    Ok(get_raw(conn, key)?
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite()))
}

/// 读取全部设置（使用默认值补齐缺失项）
pub fn load_settings(conn: &Connection) -> AppResult<AppSettings> {
    let defaults = AppSettings::default();

    let theme_raw = get_raw(conn, "theme")?.unwrap_or_else(|| DEFAULT_THEME.to_string());
    let theme = if VALID_THEMES.contains(&theme_raw.as_str()) {
        theme_raw
    } else {
        DEFAULT_THEME.to_string()
    };

    Ok(AppSettings {
        always_on_top: get_bool(conn, "always_on_top", defaults.always_on_top)?,
        opacity: get_f64(conn, "opacity", DEFAULT_OPACITY)?.clamp(MIN_OPACITY, MAX_OPACITY),
        window_width: get_f64(conn, "window_width", DEFAULT_WINDOW_WIDTH)?
            .clamp(240.0, 10000.0),
        window_height: get_f64(conn, "window_height", DEFAULT_WINDOW_HEIGHT)?
            .clamp(240.0, 10000.0),
        window_x: get_opt_f64(conn, "window_x")?,
        window_y: get_opt_f64(conn, "window_y")?,
        theme,
        locked: get_bool(conn, "locked", false)?,
        widget_enabled: get_bool(conn, "widget_enabled", false)?,
        autostart: get_bool(conn, "autostart", false)?,
    })
}

/// 当前是否处于锁定状态
pub fn is_locked(conn: &Connection) -> AppResult<bool> {
    get_bool(conn, "locked", false)
}

/// 锁定后禁止所有业务写操作（防误触；非安全保护）
pub fn ensure_unlocked(conn: &Connection) -> AppResult<()> {
    if is_locked(conn)? {
        Err(AppError::Locked)
    } else {
        Ok(())
    }
}

/// 局部更新设置：校验参数、处理开机启动开关并写回数据库
pub fn apply_patch(state: &AppState, app: &AppHandle, patch: SettingsPatch) -> AppResult<AppSettings> {
    let conn = state.conn()?;
    let current = load_settings(&conn)?;

    if let Some(theme) = patch.theme.as_deref() {
        if !VALID_THEMES.contains(&theme) {
            return Err(AppError::Validation(format!("未知的主题：{theme}")));
        }
    }
    if let Some(opacity) = patch.opacity {
        if !opacity.is_finite() || !(MIN_OPACITY..=MAX_OPACITY).contains(&opacity) {
            return Err(AppError::Validation("透明度需在 0% 到 100% 之间".into()));
        }
    }
    if let Some(width) = patch.window_width {
        if !width.is_finite() || !(200.0..=10000.0).contains(&width) {
            return Err(AppError::Validation("窗口宽度超出有效范围".into()));
        }
    }
    if let Some(height) = patch.window_height {
        if !height.is_finite() || !(200.0..=10000.0).contains(&height) {
            return Err(AppError::Validation("窗口高度超出有效范围".into()));
        }
    }

    // 开机启动：调用系统能力（Windows 启动项 / macOS 登录启动项）
    if let Some(autostart) = patch.autostart {
        if autostart != current.autostart {
            let manager = app.autolaunch();
            let result = if autostart {
                manager.enable()
            } else {
                manager.disable()
            };
            if let Err(e) = result {
                return Err(AppError::System(format!("设置开机启动失败：{e}")));
            }
            set_raw(&conn, "autostart", bool_str(autostart))?;
        }
    }

    if let Some(value) = patch.always_on_top {
        set_raw(&conn, "always_on_top", bool_str(value))?;
    }
    if let Some(value) = patch.opacity {
        set_raw(&conn, "opacity", &format!("{value}"))?;
    }
    if let Some(value) = patch.window_width {
        set_raw(&conn, "window_width", &format!("{value}"))?;
    }
    if let Some(value) = patch.window_height {
        set_raw(&conn, "window_height", &format!("{value}"))?;
    }
    if let Some(value) = patch.window_x {
        if value.is_finite() {
            set_raw(&conn, "window_x", &format!("{value}"))?;
        }
    }
    if let Some(value) = patch.window_y {
        if value.is_finite() {
            set_raw(&conn, "window_y", &format!("{value}"))?;
        }
    }
    if let Some(theme) = patch.theme.as_deref() {
        set_raw(&conn, "theme", theme)?;
    }
    if let Some(value) = patch.locked {
        set_raw(&conn, "locked", bool_str(value))?;
    }
    if let Some(value) = patch.widget_enabled {
        set_raw(&conn, "widget_enabled", bool_str(value))?;
    }

    load_settings(&conn)
}

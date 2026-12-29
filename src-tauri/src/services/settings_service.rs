use std::collections::BTreeMap;

use rusqlite::Connection;
use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

use crate::error::{AppError, AppResult};
use crate::models::settings::{
    AppSettings, SettingsPatch, DEFAULT_BG_DIM, DEFAULT_BG_FIT, DEFAULT_BG_OPACITY,
    DEFAULT_MCP_PORT, DEFAULT_OPACITY, DEFAULT_THEME, DEFAULT_WINDOW_HEIGHT, DEFAULT_WINDOW_WIDTH,
    MAX_BG_DIM, MAX_OPACITY, MIN_MCP_PORT, MIN_OPACITY, VALID_BG_FITS, VALID_THEMES,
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

/// 校验并规范化颜色值：仅接受 #RRGGBB（统一转为小写）
fn normalize_hex_color(value: &str) -> Option<String> {
    let v = value.trim();
    if v.len() == 7 && v.starts_with('#') && v[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(v.to_ascii_lowercase())
    } else {
        None
    }
}

/// 读取序号单独颜色规则；损坏或非法的条目会被忽略
fn load_seq_colors(conn: &Connection) -> AppResult<BTreeMap<u64, String>> {
    let raw = get_raw(conn, "seq_colors")?.unwrap_or_default();
    let parsed: BTreeMap<u64, String> = serde_json::from_str(&raw).unwrap_or_default();
    Ok(parsed
        .into_iter()
        .filter_map(|(seq, color)| {
            if seq == 0 {
                return None;
            }
            normalize_hex_color(&color).map(|c| (seq, c))
        })
        .collect())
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

    let background_fit_raw = get_raw(conn, "background_fit")?.unwrap_or_else(|| DEFAULT_BG_FIT.to_string());
    let background_fit = if VALID_BG_FITS.contains(&background_fit_raw.as_str()) {
        background_fit_raw
    } else {
        DEFAULT_BG_FIT.to_string()
    };
    let mcp_port = get_raw(conn, "mcp_port")?
        .and_then(|v| v.parse::<u16>().ok())
        .filter(|p| *p >= MIN_MCP_PORT)
        .unwrap_or(DEFAULT_MCP_PORT);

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
        background_image: get_raw(conn, "background_image")?
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty()),
        background_opacity: get_f64(conn, "background_opacity", DEFAULT_BG_OPACITY)?
            .clamp(0.0, 1.0),
        background_dim: get_f64(conn, "background_dim", DEFAULT_BG_DIM)?
            .clamp(0.0, MAX_BG_DIM),
        background_fit,
        background_widget: get_bool(conn, "background_widget", true)?,
        mcp_enabled: get_bool(conn, "mcp_enabled", false)?,
        mcp_port,
        mcp_token: get_raw(conn, "mcp_token")?.unwrap_or_default(),
        seq_color: get_raw(conn, "seq_color")?
            .and_then(|v| normalize_hex_color(&v))
            .unwrap_or_default(),
        seq_colors: load_seq_colors(conn)?,
        reminder_popup: get_bool(conn, "reminder_popup", true)?,
        reminder_system_notify: get_bool(conn, "reminder_system_notify", true)?,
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
    if let Some(opacity) = patch.background_opacity {
        if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
            return Err(AppError::Validation("背景图不透明度需在 0% 到 100% 之间".into()));
        }
    }
    if let Some(dim) = patch.background_dim {
        if !dim.is_finite() || !(0.0..=MAX_BG_DIM).contains(&dim) {
            return Err(AppError::Validation("背景遮罩浓度需在 0% 到 90% 之间".into()));
        }
    }
    if let Some(fit) = patch.background_fit.as_deref() {
        if !VALID_BG_FITS.contains(&fit) {
            return Err(AppError::Validation(format!("未知的背景图适应方式：{fit}")));
        }
    }
    if let Some(port) = patch.mcp_port {
        if port < MIN_MCP_PORT {
            return Err(AppError::Validation("MCP 端口需在 1024 到 65535 之间".into()));
        }
    }
    // 序号颜色：默认色为空字符串表示跟随主题；规则只接受正整数序号与 #RRGGBB 颜色
    let seq_color = match patch.seq_color.as_deref() {
        Some(v) if v.trim().is_empty() => Some(String::new()),
        Some(v) => match normalize_hex_color(v) {
            Some(c) => Some(c),
            None => return Err(AppError::Validation("序号颜色需为 #RRGGBB 格式".into())),
        },
        None => None,
    };
    let seq_colors = match patch.seq_colors.as_ref() {
        Some(rules) => {
            let mut normalized = BTreeMap::new();
            for (seq, color) in rules {
                if *seq == 0 {
                    return Err(AppError::Validation("序号需为大于 0 的整数".into()));
                }
                let Some(c) = normalize_hex_color(color) else {
                    return Err(AppError::Validation(format!("序号 {seq} 的颜色需为 #RRGGBB 格式")));
                };
                normalized.insert(*seq, c);
            }
            Some(normalized)
        }
        None => None,
    };
    let reminder_popup = patch.reminder_popup.unwrap_or(current.reminder_popup);
    let reminder_system_notify = patch
        .reminder_system_notify
        .unwrap_or(current.reminder_system_notify);
    if !reminder_popup && !reminder_system_notify {
        return Err(AppError::Validation("至少需要开启一种提醒方式".into()));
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
    if let Some(value) = patch.background_opacity {
        set_raw(&conn, "background_opacity", &format!("{value}"))?;
    }
    if let Some(value) = patch.background_dim {
        set_raw(&conn, "background_dim", &format!("{value}"))?;
    }
    if let Some(value) = patch.background_fit.as_deref() {
        set_raw(&conn, "background_fit", value)?;
    }
    if let Some(value) = patch.background_widget {
        set_raw(&conn, "background_widget", bool_str(value))?;
    }
    if let Some(value) = patch.mcp_enabled {
        set_raw(&conn, "mcp_enabled", bool_str(value))?;
    }
    if let Some(value) = patch.mcp_port {
        set_raw(&conn, "mcp_port", &value.to_string())?;
    }
    if let Some(value) = seq_color {
        set_raw(&conn, "seq_color", &value)?;
    }
    if let Some(rules) = seq_colors {
        let json = serde_json::to_string(&rules)?;
        set_raw(&conn, "seq_colors", &json)?;
    }
    if let Some(value) = patch.reminder_popup {
        set_raw(&conn, "reminder_popup", bool_str(value))?;
    }
    if let Some(value) = patch.reminder_system_notify {
        set_raw(&conn, "reminder_system_notify", bool_str(value))?;
    }

    let updated = load_settings(&conn)?;
    // 首次开启 MCP 服务且尚无令牌时自动生成
    if updated.mcp_enabled && updated.mcp_token.trim().is_empty() {
        let token = generate_mcp_token();
        set_raw(&conn, "mcp_token", &token)?;
        return load_settings(&conn);
    }
    Ok(updated)
}

/// 生成新的 MCP 访问令牌（32 位十六进制随机串）
pub fn generate_mcp_token() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory_conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE app_settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
        )
        .unwrap();
        conn
    }

    #[test]
    fn hex_color_normalization() {
        assert_eq!(normalize_hex_color("#A1b2C3").as_deref(), Some("#a1b2c3"));
        assert_eq!(normalize_hex_color(" #ff0000 ").as_deref(), Some("#ff0000"));
        assert_eq!(normalize_hex_color("#fff"), None);
        assert_eq!(normalize_hex_color("ff0000"), None);
        assert_eq!(normalize_hex_color("#gggggg"), None);
        assert_eq!(normalize_hex_color(""), None);
    }

    #[test]
    fn seq_settings_load_and_ignore_invalid_entries() {
        let conn = memory_conn();
        set_raw(&conn, "seq_color", "#AbCdEf").unwrap();
        set_raw(&conn, "seq_colors", r##"{"1":"#FF0000","2":"bad","3":"#00AA00"}"##).unwrap();
        let settings = load_settings(&conn).unwrap();
        assert_eq!(settings.seq_color, "#abcdef");
        assert_eq!(settings.seq_colors.get(&1).map(String::as_str), Some("#ff0000"));
        assert_eq!(settings.seq_colors.get(&2), None);
        assert_eq!(settings.seq_colors.get(&3).map(String::as_str), Some("#00aa00"));

        set_raw(&conn, "seq_color", "not-a-color").unwrap();
        set_raw(&conn, "seq_colors", "{bad json").unwrap();
        let settings = load_settings(&conn).unwrap();
        assert_eq!(settings.seq_color, "");
        assert!(settings.seq_colors.is_empty());
    }

    #[test]
    fn seq_settings_patch_deserialization() {
        let patch: SettingsPatch = serde_json::from_str(
            r##"{"seqColor":"#AABBCC","seqColors":{"1":"#ff0000","999999999":"#00ff00"}}"##,
        )
        .unwrap();
        assert_eq!(patch.seq_color.as_deref(), Some("#AABBCC"));
        let rules = patch.seq_colors.unwrap();
        assert_eq!(rules.get(&1).map(String::as_str), Some("#ff0000"));
        assert_eq!(rules.get(&999_999_999).map(String::as_str), Some("#00ff00"));
    }
}

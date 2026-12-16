use std::cmp::Ordering;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use chrono::{DateTime, Local, SecondsFormat, Utc};
use rusqlite::{Connection, OpenFlags};
use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

use crate::database::migrations;
use crate::error::{AppError, AppResult};
use crate::models::settings::{
    AppSettings, BackupInfo, SettingsPatch, DEFAULT_OPACITY, DEFAULT_THEME, DEFAULT_WINDOW_HEIGHT,
    DEFAULT_WINDOW_WIDTH, MAX_OPACITY, MIN_OPACITY, VALID_THEMES,
};
use crate::services::overdue_service;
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
            return Err(AppError::Validation("透明度需在 20% 到 100% 之间".into()));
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

// ---------------------------------------------------------------------------
// 数据库备份与恢复
// ---------------------------------------------------------------------------

/// 手动备份数据库：在 backups 目录生成 `todo-backup-YYYYMMDD-HHMMSS.db`
pub fn create_backup(state: &AppState) -> AppResult<BackupInfo> {
    let conn = state.conn()?;
    let dir = &state.backups_dir;
    fs::create_dir_all(dir)?;

    let now_local = Local::now();
    let mut file_name = format!("todo-backup-{}.db", now_local.format("%Y%m%d-%H%M%S"));
    let mut path: PathBuf = dir.join(&file_name);
    if path.exists() {
        file_name = format!(
            "todo-backup-{}-{:03}.db",
            now_local.format("%Y%m%d-%H%M%S"),
            now_local.timestamp_subsec_millis()
        );
        path = dir.join(&file_name);
    }
    if path.exists() {
        return Err(AppError::Validation("同一时刻的备份文件已存在，请稍后重试".into()));
    }

    // VACUUM INTO 会生成一份一致且紧凑的数据库副本（包含 WAL 中尚未合并的数据）
    let path_str = path.to_string_lossy().to_string();
    conn.execute("VACUUM INTO ?1", rusqlite::params![path_str])?;

    let size_bytes = fs::metadata(&path)?.len();
    Ok(BackupInfo {
        path: path_str,
        file_name,
        size_bytes,
        created_at: overdue_service::now_utc_iso(),
    })
}

/// 列出 backups 目录中的备份文件（按文件名倒序，即最新在前）
pub fn list_backups(state: &AppState) -> AppResult<Vec<BackupInfo>> {
    let dir = &state.backups_dir;
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let mut list = Vec::new();
    for entry in fs::read_dir(dir)? {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("db") {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let created: DateTime<Utc> = meta
            .modified()
            .map(DateTime::<Utc>::from)
            .unwrap_or_else(|_| DateTime::<Utc>::from(std::time::SystemTime::UNIX_EPOCH));
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        list.push(BackupInfo {
            path: path.to_string_lossy().to_string(),
            file_name,
            size_bytes: meta.len(),
            created_at: created.to_rfc3339_opts(SecondsFormat::Secs, true),
        });
    }

    list.sort_by(|a, b| match b.file_name.cmp(&a.file_name) {
        Ordering::Equal => b.created_at.cmp(&a.created_at),
        other => other,
    });
    Ok(list)
}

/// 从备份文件恢复数据库（覆盖当前全部数据）
pub fn restore_from_backup(state: &AppState, backup_path: &str) -> AppResult<AppSettings> {
    let path = PathBuf::from(backup_path);
    if !path.is_file() {
        return Err(AppError::Validation("备份文件不存在".into()));
    }

    let mut guard = state.conn()?;
    ensure_unlocked(&guard)?;

    let source = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;

    // 校验备份文件确实是 TodoDesktop 的数据库
    {
        let count: i64 = source.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('tasks', 'task_occurrences', 'app_settings')",
            [],
            |row| row.get(0),
        )?;
        if count < 3 {
            return Err(AppError::Validation(
                "所选文件不是有效的 TodoDesktop 备份".into(),
            ));
        }
    }

    // 使用 SQLite Online Backup API 把备份内容复制到当前连接，无需关闭应用
    {
        let dst: &mut Connection = &mut guard;
        let mut backup = rusqlite::backup::Backup::new(&source, dst)?;
        backup.run_to_completion(100, Duration::from_millis(10), None)?;
    }
    drop(source);

    // 恢复后重新开启外键约束并执行迁移（兼容旧版本备份），再读取恢复后的设置
    guard.execute_batch("PRAGMA foreign_keys = ON;")?;
    migrations::run(&guard)?;
    load_settings(&guard)
}

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::Connection;
use tauri::{AppHandle, Manager};

use crate::error::{AppError, AppResult};

use super::migrations;

/// 应用数据目录名：
///   Windows  %APPDATA%/TodoDesktop/
///   macOS    ~/Library/Application Support/TodoDesktop/
pub const APP_DIR_NAME: &str = "TodoDesktop";

/// 应用数据根目录（通过 Tauri 系统目录 API 获取基础路径，不写死用户目录）
pub fn app_data_dir(app: &AppHandle) -> AppResult<PathBuf> {
    let base = app
        .path()
        .data_dir()
        .map_err(|e| AppError::System(format!("无法获取应用数据目录：{e}")))?;
    Ok(base.join(APP_DIR_NAME))
}

pub fn db_path(app: &AppHandle) -> AppResult<PathBuf> {
    Ok(app_data_dir(app)?.join("todo.db"))
}

pub fn backups_dir(app: &AppHandle) -> AppResult<PathBuf> {
    let dir = app_data_dir(app)?.join("backups");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn open_connection(path: &Path) -> AppResult<Connection> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
    Ok(conn)
}

/// 打开数据库并执行迁移（程序启动与恢复备份后都会调用）
pub fn init(app: &AppHandle) -> AppResult<Connection> {
    let path = db_path(app)?;
    let conn = open_connection(&path)?;
    migrations::run(&conn)?;
    Ok(conn)
}

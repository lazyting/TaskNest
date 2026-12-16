use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::Connection;

use crate::error::{AppError, AppResult};

use super::migrations;

/// 数据目录：程序所在目录（即安装目录，安装时由用户在安装程序中选择）。
/// 所有数据（todo.db）都保存在该目录下，不使用固定的默认数据目录。
pub fn data_dir() -> AppResult<PathBuf> {
    let exe = std::env::current_exe()
        .map_err(|e| AppError::System(format!("无法获取程序所在目录：{e}")))?;
    let dir = exe
        .parent()
        .ok_or_else(|| AppError::System("无法获取程序所在目录".into()))?
        .to_path_buf();
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn db_path() -> AppResult<PathBuf> {
    Ok(data_dir()?.join("todo.db"))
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

/// 打开数据库并执行迁移（程序启动时调用）
pub fn init() -> AppResult<Connection> {
    let path = db_path()?;
    let conn = open_connection(&path)?;
    migrations::run(&conn)?;
    Ok(conn)
}

use rusqlite::Connection;

use crate::error::AppResult;

struct Migration {
    version: i64,
    sql: &'static str,
}

/// 按版本号顺序追加迁移脚本；程序升级时新增条目即可自动迁移
const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        sql: include_str!("../../migrations/001_init.sql"),
    },
    Migration {
        version: 2,
        sql: include_str!("../../migrations/002_due_date_time.sql"),
    },
];

/// 执行数据库迁移，返回当前结构版本
pub fn run(conn: &Connection) -> AppResult<i64> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS schema_version (version INTEGER NOT NULL);")?;

    let current: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_version",
        [],
        |row| row.get(0),
    )?;

    let mut version = current;
    for migration in MIGRATIONS {
        if migration.version > current {
            conn.execute_batch(migration.sql)?;
            conn.execute(
                "INSERT INTO schema_version (version) VALUES (?1)",
                [migration.version],
            )?;
            version = migration.version;
        }
    }
    Ok(version)
}

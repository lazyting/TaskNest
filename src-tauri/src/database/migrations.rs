use rusqlite::Connection;
use serde::Deserialize;

use crate::error::AppResult;
use crate::models::task::{CalendarKind, RepeatRule, YearlyDate};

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
    Migration {
        version: 3,
        sql: include_str!("../../migrations/003_repeat_rules_multi.sql"),
    },
];

/// 旧版周期规则 JSON（每月单个 day、每年单个 month/day），仅用于迁移
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum LegacyRepeatRule {
    Daily,
    Weekly { weekdays: Vec<u8> },
    Monthly { day: u8 },
    Yearly { month: u32, day: u32 },
}

/// 将旧格式的 repeat_rule 统一转换为新格式（每月 days 列表、每年 dates 列表），
/// 已是新格式的记录保持不变；可重复执行（幂等）。
fn normalize_repeat_rules(conn: &Connection) -> AppResult<()> {
    let rows: Vec<(i64, String)> = {
        let mut stmt = conn.prepare(
            "SELECT id, repeat_rule FROM tasks WHERE repeat_rule IS NOT NULL AND repeat_rule != ''",
        )?;
        let mapped = stmt.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))?;
        let mut list = Vec::new();
        for item in mapped {
            list.push(item?);
        }
        list
    };

    for (id, raw) in rows {
        if serde_json::from_str::<RepeatRule>(&raw).is_ok() {
            continue;
        }
        let Ok(legacy) = serde_json::from_str::<LegacyRepeatRule>(&raw) else {
            continue;
        };
        let converted = match legacy {
            LegacyRepeatRule::Daily => RepeatRule::Daily,
            LegacyRepeatRule::Weekly { weekdays } => RepeatRule::Weekly { weekdays },
            LegacyRepeatRule::Monthly { day } => RepeatRule::Monthly { days: vec![day] },
            LegacyRepeatRule::Yearly { month, day } => RepeatRule::Yearly {
                dates: vec![YearlyDate {
                    month,
                    day,
                    calendar: CalendarKind::Solar,
                }],
            },
        };
        let json = serde_json::to_string(&converted)?;
        conn.execute(
            "UPDATE tasks SET repeat_rule = ?1 WHERE id = ?2",
            rusqlite::params![json, id],
        )?;
    }
    Ok(())
}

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
    // 迁移后统一转换旧格式的周期规则 JSON
    normalize_repeat_rules(conn)?;

    Ok(version)
}

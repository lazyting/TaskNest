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
    Migration {
        version: 4,
        sql: include_str!("../../migrations/004_work_items.sql"),
    },
    Migration {
        version: 5,
        sql: include_str!("../../migrations/005_unscheduled_tasks.sql"),
    },
    Migration {
        version: 6,
        sql: include_str!("../../migrations/006_task_subtasks.sql"),
    },
    Migration {
        version: 7,
        sql: include_str!("../../migrations/007_reminders.sql"),
    },
    Migration {
        version: 8,
        sql: include_str!("../../migrations/008_task_source_work_item.sql"),
    },
    Migration {
        version: 9,
        sql: include_str!("../../migrations/009_in_progress.sql"),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// 迁移 005 之前（v4）的完整表结构脚本
    const LEGACY_SQL: &[&str] = &[
        include_str!("../../migrations/001_init.sql"),
        include_str!("../../migrations/002_due_date_time.sql"),
        include_str!("../../migrations/003_repeat_rules_multi.sql"),
        include_str!("../../migrations/004_work_items.sql"),
    ];

    fn column_notnull(conn: &Connection, table: &str, column: &str) -> i64 {
        let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})")).unwrap();
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, String>(1)?, row.get::<_, i64>(3)?)))
            .unwrap();
        for row in rows {
            let (name, notnull) = row.unwrap();
            if name == column {
                return notnull;
            }
        }
        panic!("{table} 缺少列 {column}");
    }

    #[test]
    fn fresh_migration_allows_null_dates_and_returns_latest_version() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        let version = run(&conn).unwrap();
        assert_eq!(version, 9);
        assert_eq!(column_notnull(&conn, "tasks", "start_date"), 0);
        assert_eq!(column_notnull(&conn, "tasks", "reminder"), 0);
        assert_eq!(column_notnull(&conn, "tasks", "source_work_item_id"), 0);
        assert_eq!(column_notnull(&conn, "task_occurrences", "plan_date"), 0);
        assert_eq!(column_notnull(&conn, "task_occurrences", "started_at"), 0);
        let fk: i64 = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0)).unwrap();
        assert_eq!(fk, 1);
        let subtask_table: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'task_subtasks'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(subtask_table, 1);
        for table in [
            "task_reminder_log",
            "task_reminder_snooze",
            "task_schedule_logs",
        ] {
            let exists: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                    [table],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(exists, 1, "缺少表 {table}");
        }
    }

    #[test]
    fn upgrade_from_v4_preserves_data_and_keeps_foreign_keys() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        for sql in LEGACY_SQL {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_version (version INTEGER NOT NULL);
             INSERT INTO schema_version (version) VALUES (1), (2), (3), (4);
             INSERT INTO tasks (id, title, description, task_type, repeat_type, start_date, created_at, updated_at)
             VALUES (1, '旧待办', '', 0, 0, '2026-12-20', '2026-12-20T00:00:00Z', '2026-12-20T00:00:00Z');
             INSERT INTO tasks (id, title, description, task_type, repeat_type, repeat_rule, start_date, is_active, created_at, updated_at)
             VALUES (2, '旧周期', '', 1, 1, '{\"type\":\"daily\"}', '2026-12-20', 1, '2026-12-20T00:00:00Z', '2026-12-20T00:00:00Z');
             INSERT INTO task_occurrences (task_id, plan_date, status, created_at)
             VALUES (1, '2026-12-20', 0, '2026-12-20T00:00:00Z'), (2, '2026-12-20', 1, '2026-12-20T00:00:00Z');",
        )
        .unwrap();

        let version = run(&conn).unwrap();
        assert_eq!(version, 9);

        // 外键开关恢复为 ON，且不存在外键冲突
        let fk: i64 = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0)).unwrap();
        assert_eq!(fk, 1);
        {
            let mut stmt = conn.prepare("PRAGMA foreign_key_check").unwrap();
            let mut rows = stmt.query([]).unwrap();
            assert!(rows.next().unwrap().is_none(), "迁移后不应存在外键冲突");
        }

        // 旧数据与主键原样保留
        let (tasks, occs): (i64, i64) = conn
            .query_row(
                "SELECT (SELECT COUNT(*) FROM tasks), (SELECT COUNT(*) FROM task_occurrences)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((tasks, occs), (2, 2));
        let (title, start_date): (String, String) = conn
            .query_row("SELECT title, start_date FROM tasks WHERE id = 1", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!((title.as_str(), start_date.as_str()), ("旧待办", "2026-12-20"));

        // 自增序列从原最大值之后继续分配
        conn.execute(
            "INSERT INTO tasks (title, description, task_type, repeat_type, start_date, created_at, updated_at) \
             VALUES ('新无日期待办', '', 0, 0, NULL, '2026-12-25T00:00:00Z', '2026-12-25T00:00:00Z')",
            [],
        )
        .unwrap();
        assert_eq!(conn.last_insert_rowid(), 3);
        conn.execute(
            "INSERT INTO task_occurrences (task_id, plan_date, status, created_at) \
             VALUES (3, NULL, 0, '2026-12-25T00:00:00Z')",
            [],
        )
        .unwrap();
        let occ_id = conn.last_insert_rowid();
        assert_eq!(occ_id, 3);

        // 子项外键级联：删除任务后其执行记录与子项一并删除
        conn.execute(
            "INSERT INTO task_subtasks (occurrence_id, title, is_done, sort_order, created_at, updated_at) \
             VALUES (?1, '子项', 0, 0, '2026-12-25T00:00:00Z', '2026-12-25T00:00:00Z')",
            [occ_id],
        )
        .unwrap();
        let subtask_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM task_subtasks", [], |r| r.get(0))
            .unwrap();
        assert_eq!(subtask_count, 1);
        conn.execute("DELETE FROM tasks WHERE id = 3", []).unwrap();
        let leftovers: i64 = conn
            .query_row(
                "SELECT (SELECT COUNT(*) FROM task_occurrences WHERE task_id = 3) + (SELECT COUNT(*) FROM task_subtasks)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(leftovers, 0);
    }
}

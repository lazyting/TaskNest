-- 普通待办支持"无日期"（未安排）：计划日期允许为空。
-- SQLite 不支持直接修改列约束，按官方推荐流程重建 tasks / task_occurrences 两张表，
-- 保留原有数据、主键、外键与索引；周期任务的 start_date / plan_date 仍由业务层保证必填。

PRAGMA foreign_keys = OFF;

BEGIN;

CREATE TABLE tasks_new (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    title               TEXT    NOT NULL,
    description         TEXT    NOT NULL DEFAULT '',
    task_type           INTEGER NOT NULL DEFAULT 0, -- 0 普通, 1 周期
    repeat_type         INTEGER NOT NULL DEFAULT 0, -- 0 不重复, 1 每天, 2 每周, 3 每月, 4 每年
    repeat_rule         TEXT,                       -- 周期规则 JSON
    start_date          TEXT,                       -- 普通待办：计划日期（NULL 表示未安排）；周期任务：开始日期（必填）
    end_date            TEXT,                       -- 周期任务结束日期（可选）
    plan_time           TEXT,                       -- 普通待办计划时间 (HH:MM，可选)
    due_at              TEXT,                       -- 普通待办具体截止时间 (ISO 8601 UTC，可选)
    default_due_time    TEXT,                       -- 周期任务默认截止时间 (HH:MM，可选；留空按当日 23:59)
    is_active           INTEGER NOT NULL DEFAULT 1, -- 周期任务是否启用（0 表示已暂停）
    last_generated_date TEXT,                       -- 最后一次生成执行记录的日期（用于增量补齐）
    paused_at           TEXT,                       -- 最近一次暂停时间 (ISO 8601 UTC)
    created_at          TEXT    NOT NULL,
    updated_at          TEXT    NOT NULL,
    due_date            TEXT,                       -- 普通待办截止日期 YYYY-MM-DD（可选）
    due_time            TEXT,                       -- 普通待办截止时间 HH:MM（可选）
    due_is_default      INTEGER NOT NULL DEFAULT 0  -- 是否使用"未选择时间 → 当天 23:59:59"默认规则
);

INSERT INTO tasks_new (
    id, title, description, task_type, repeat_type, repeat_rule, start_date, end_date,
    plan_time, due_at, default_due_time, is_active, last_generated_date, paused_at,
    created_at, updated_at, due_date, due_time, due_is_default
)
SELECT
    id, title, description, task_type, repeat_type, repeat_rule, start_date, end_date,
    plan_time, due_at, default_due_time, is_active, last_generated_date, paused_at,
    created_at, updated_at, due_date, due_time, due_is_default
FROM tasks;

CREATE TABLE task_occurrences_new (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    task_id      INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    plan_date    TEXT,                              -- 计划日期 (YYYY-MM-DD, 本地日期；NULL 表示未安排)
    due_at       TEXT,                              -- 截止时间 (ISO 8601 UTC)
    status       INTEGER NOT NULL DEFAULT 0,        -- 0 待办, 1 已完成, 2 已取消
    completed_at TEXT,                              -- 实际完成时间 (ISO 8601 UTC)
    created_at   TEXT    NOT NULL
);

INSERT INTO task_occurrences_new (id, task_id, plan_date, due_at, status, completed_at, created_at)
SELECT id, task_id, plan_date, due_at, status, completed_at, created_at
FROM task_occurrences;

DROP TABLE task_occurrences;
DROP TABLE tasks;

ALTER TABLE tasks_new RENAME TO tasks;
ALTER TABLE task_occurrences_new RENAME TO task_occurrences;

-- 通过 task_id + plan_date 唯一约束防止重复生成（plan_date 为 NULL 时按 SQLite 语义互不冲突，仅用于唯一一条无日期记录）
CREATE UNIQUE INDEX IF NOT EXISTS idx_task_occurrence_unique
    ON task_occurrences(task_id, plan_date);

CREATE INDEX IF NOT EXISTS idx_occurrence_plan_date
    ON task_occurrences(plan_date);

CREATE INDEX IF NOT EXISTS idx_occurrence_task_id
    ON task_occurrences(task_id);

COMMIT;

PRAGMA foreign_keys = ON;

-- TodoDesktop 初始数据库结构（version 1）
-- 说明：在 PRD 建议的 4 张表基础上，为满足功能需求补充了少量字段：
--   tasks.plan_time / tasks.due_at             普通待办的"计划时间"和"具体截止时间"
--   tasks.last_generated_date / tasks.paused_at 周期任务补齐与暂停区间追踪（暂停期间不生成记录）

CREATE TABLE IF NOT EXISTS tasks (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    title               TEXT    NOT NULL,
    description         TEXT    NOT NULL DEFAULT '',
    task_type           INTEGER NOT NULL DEFAULT 0, -- 0 普通, 1 周期
    repeat_type         INTEGER NOT NULL DEFAULT 0, -- 0 不重复, 1 每天, 2 每周, 3 每月, 4 每年
    repeat_rule         TEXT,                       -- 周期规则 JSON
    start_date          TEXT    NOT NULL,           -- 普通待办：计划日期；周期任务：开始日期 (YYYY-MM-DD, 本地日期)
    end_date            TEXT,                       -- 周期任务结束日期（可选）
    plan_time           TEXT,                       -- 普通待办计划时间 (HH:MM，可选)
    due_at              TEXT,                       -- 普通待办具体截止时间 (ISO 8601 UTC，可选)
    default_due_time    TEXT,                       -- 周期任务默认截止时间 (HH:MM，可选；留空按当日 23:59)
    is_active           INTEGER NOT NULL DEFAULT 1, -- 周期任务是否启用（0 表示已暂停）
    last_generated_date TEXT,                       -- 最后一次生成执行记录的日期（用于增量补齐）
    paused_at           TEXT,                       -- 最近一次暂停时间 (ISO 8601 UTC)
    created_at          TEXT    NOT NULL,
    updated_at          TEXT    NOT NULL
);

CREATE TABLE IF NOT EXISTS task_occurrences (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    task_id      INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    plan_date    TEXT    NOT NULL,                  -- 计划日期 (YYYY-MM-DD, 本地日期)
    due_at       TEXT,                              -- 截止时间 (ISO 8601 UTC)
    status       INTEGER NOT NULL DEFAULT 0,        -- 0 待办, 1 已完成, 2 已取消
    completed_at TEXT,                              -- 实际完成时间 (ISO 8601 UTC)
    created_at   TEXT    NOT NULL
);

-- 通过 task_id + plan_date 唯一约束防止重复生成
CREATE UNIQUE INDEX IF NOT EXISTS idx_task_occurrence_unique
    ON task_occurrences(task_id, plan_date);

CREATE INDEX IF NOT EXISTS idx_occurrence_plan_date
    ON task_occurrences(plan_date);

CREATE INDEX IF NOT EXISTS idx_occurrence_task_id
    ON task_occurrences(task_id);

CREATE TABLE IF NOT EXISTS app_settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

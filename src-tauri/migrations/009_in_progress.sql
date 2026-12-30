-- 手动「进行中」与改期轨迹：
--   task_occurrences.started_at：用户手动开始（标记进行中）的时间（UTC ISO 8601）；
--     为空表示未开始。不新增状态值，任务状态仍为 0 待办 / 1 已完成 / 2 已取消，
--     「进行中」由 状态为待办且 started_at 非空 推导；完成 / 取消 / 重开时清空。
--   task_schedule_logs：逾期进行中的待办「重开并另选时间」时记录一条轨迹，保存调整前后的起止时间。

ALTER TABLE task_occurrences ADD COLUMN started_at TEXT;

CREATE TABLE IF NOT EXISTS task_schedule_logs (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    task_id        INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    old_start_date TEXT,                              -- 调整前：计划日期（开始日期）
    old_plan_time  TEXT,                              -- 调整前：计划时间 HH:MM
    old_due_date   TEXT,                              -- 调整前：截止日期
    old_due_time   TEXT,                              -- 调整前：截止时间 HH:MM（为空表示按当天 23:59:59）
    old_due_at     TEXT,                              -- 调整前：截止时间（UTC ISO 8601）
    new_start_date TEXT,                              -- 调整后：计划日期（开始日期）
    new_plan_time  TEXT,                              -- 调整后：计划时间 HH:MM
    new_due_date   TEXT,                              -- 调整后：截止日期（可为空，表示不判断延期）
    new_due_time   TEXT,                              -- 调整后：截止时间 HH:MM
    new_due_at     TEXT,                              -- 调整后：截止时间（UTC ISO 8601）
    created_at     TEXT    NOT NULL                   -- 本次重开改期的时间（UTC ISO 8601）
);

CREATE INDEX IF NOT EXISTS idx_task_schedule_logs_task
    ON task_schedule_logs(task_id, id);

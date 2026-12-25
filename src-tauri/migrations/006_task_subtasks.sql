-- 待办子项（一层子项清单）：挂在执行记录上。
-- 普通待办只有唯一一条执行记录，因此子项天然随任务保存与级联删除；
-- 周期任务暂不支持子项（后续如需支持，可按"模板定义 + 生成时快照"扩展）。

CREATE TABLE IF NOT EXISTS task_subtasks (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    occurrence_id INTEGER NOT NULL REFERENCES task_occurrences(id) ON DELETE CASCADE,
    title         TEXT    NOT NULL,
    is_done       INTEGER NOT NULL DEFAULT 0, -- 0 未完成, 1 已完成
    done_at       TEXT,                       -- 勾选完成时间 (ISO 8601 UTC，可选)
    sort_order    INTEGER NOT NULL DEFAULT 0, -- 同一执行记录内的排序（从 0 开始）
    created_at    TEXT    NOT NULL,
    updated_at    TEXT    NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_task_subtasks_occurrence
    ON task_subtasks(occurrence_id, sort_order);

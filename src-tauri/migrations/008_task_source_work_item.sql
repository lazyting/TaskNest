-- 待办来源清单条目：想法 / 问题清单条目转为待办时记录关联（一条清单条目可关联多条待办）。
-- 删除清单条目时关联自动置空（ON DELETE SET NULL），待办本身保留。

ALTER TABLE tasks ADD COLUMN source_work_item_id INTEGER REFERENCES work_items(id) ON DELETE SET NULL;

CREATE INDEX IF NOT EXISTS idx_tasks_source_work_item
    ON tasks(source_work_item_id);

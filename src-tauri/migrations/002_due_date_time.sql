-- 普通待办的截止时间拆分为"截止日期 + 截止时间（可选）"：
--   due_date        本地截止日期 YYYY-MM-DD（可选，不设置则不判断延期）
--   due_time        截止时间 HH:MM（可选；为空表示未选择时间，按当天 23:59:59 计算）
--   due_is_default  是否使用了"未选择时间 → 当天 23:59:59"的默认规则（1 是 / 0 否）
ALTER TABLE tasks ADD COLUMN due_date TEXT;
ALTER TABLE tasks ADD COLUMN due_time TEXT;
ALTER TABLE tasks ADD COLUMN due_is_default INTEGER NOT NULL DEFAULT 0;

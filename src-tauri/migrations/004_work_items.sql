-- 问题清单 / 需求清单（work_items）以及为后续团队协作预留的空间与成员模型。
-- 单人模式：固定使用内置的个人空间（id = 1）与本地成员（id = 1）；
-- 后续接入团队时，只需补充空间/成员并让 workspace_service::current_context 解析当前身份，
-- 业务查询与写入已经按 workspace_id 隔离，并记录 created_by / assignee_id。

CREATE TABLE IF NOT EXISTS workspaces (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT    NOT NULL,
    kind       INTEGER NOT NULL DEFAULT 0, -- 0 个人空间，1 团队空间（预留）
    created_at TEXT    NOT NULL
);

CREATE TABLE IF NOT EXISTS workspace_members (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    display_name TEXT    NOT NULL,
    is_current   INTEGER NOT NULL DEFAULT 0, -- 1 表示本机当前身份（单人模式固定为本地成员）
    created_at   TEXT    NOT NULL
);

-- 内置个人空间与本地成员（单人模式默认操作上下文）
INSERT INTO workspaces (id, name, kind, created_at)
SELECT 1, '个人空间', 0, strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
WHERE NOT EXISTS (SELECT 1 FROM workspaces WHERE id = 1);

INSERT INTO workspace_members (id, workspace_id, display_name, is_current, created_at)
SELECT 1, 1, '我', 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
WHERE NOT EXISTS (SELECT 1 FROM workspace_members WHERE id = 1);

CREATE TABLE IF NOT EXISTS work_items (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    workspace_id INTEGER NOT NULL REFERENCES workspaces(id),
    kind         INTEGER NOT NULL,             -- 0 问题，1 需求
    title        TEXT    NOT NULL,
    description  TEXT    NOT NULL DEFAULT '',
    status       INTEGER NOT NULL DEFAULT 0,   -- 问题：0 待处理 1 处理中 2 已解决 3 已关闭；需求：0 待评估 1 已排期 2 开发中 3 已完成 4 已搁置
    priority     INTEGER NOT NULL DEFAULT 1,   -- 0 低 1 中 2 高 3 紧急
    created_by   INTEGER NOT NULL REFERENCES workspace_members(id),
    assignee_id  INTEGER REFERENCES workspace_members(id), -- 预留：团队负责人分配（单人模式默认创建者本人）
    closed_at    TEXT,                         -- 进入已解决/已关闭/已完成/已搁置的时间（UTC ISO 8601；重新打开时清空）
    created_at   TEXT    NOT NULL,
    updated_at   TEXT    NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_work_items_scope
    ON work_items(workspace_id, kind, status);

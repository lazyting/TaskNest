use rusqlite::Connection;

use crate::error::{AppError, AppResult};

/// 当前操作上下文（工作空间 + 成员）。
///
/// 团队协作预留口子：单人模式下固定返回迁移 004 内置的个人空间（id = 1）
/// 与本地成员（id = 1）。后续接入团队时，只需让 `current_context` 根据当前
/// 登录/切换的身份解析出对应空间与成员，业务层（如 `work_item_service`）已经
/// 按 `workspace_id` 隔离查询、按 `member_id` 记录创建人与负责人，无需改动
/// 表结构或各查询语句。
#[derive(Debug, Clone)]
pub struct ActorContext {
    pub workspace_id: i64,
    pub member_id: i64,
}

/// 解析当前操作身份：取标记为 `is_current = 1` 的成员及其所属空间
pub fn current_context(conn: &Connection) -> AppResult<ActorContext> {
    let mut stmt = conn.prepare_cached(
        "SELECT m.workspace_id, m.id \
         FROM workspace_members m \
         JOIN workspaces w ON w.id = m.workspace_id \
         WHERE m.is_current = 1 \
         ORDER BY m.id ASC LIMIT 1",
    )?;
    let mut rows = stmt.query([])?;
    match rows.next()? {
        Some(row) => Ok(ActorContext {
            workspace_id: row.get(0)?,
            member_id: row.get(1)?,
        }),
        None => Err(AppError::System(
            "未找到当前工作空间成员，请检查数据库初始化".into(),
        )),
    }
}

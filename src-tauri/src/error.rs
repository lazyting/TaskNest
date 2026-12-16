use std::sync::PoisonError;

/// 应用统一错误类型，可通过 `Result<T, AppError>` 直接返回给前端（序列化为字符串）。
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("数据库错误：{0}")]
    Database(#[from] rusqlite::Error),
    #[error("系统错误：{0}")]
    Tauri(#[from] tauri::Error),
    #[error("IO 错误：{0}")]
    Io(#[from] std::io::Error),
    #[error("数据格式错误：{0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Validation(String),
    #[error("应用已锁定，请先解锁后再操作")]
    Locked,
    #[error("未找到记录：{0}")]
    NotFound(String),
    #[error("系统错误：{0}")]
    System(String),
}

impl<T> From<PoisonError<T>> for AppError {
    fn from(_: PoisonError<T>) -> Self {
        AppError::System("内部状态锁异常".into())
    }
}

impl serde::Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;

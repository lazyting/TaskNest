use serde::{Deserialize, Serialize};

pub const DEFAULT_THEME: &str = "light";
pub const DEFAULT_OPACITY: f64 = 0.92;
pub const DEFAULT_WINDOW_WIDTH: f64 = 320.0;
pub const DEFAULT_WINDOW_HEIGHT: f64 = 500.0;
pub const MIN_OPACITY: f64 = 0.2;
pub const MAX_OPACITY: f64 = 1.0;
pub const VALID_THEMES: [&str; 4] = ["light", "dark", "mint", "warm"];

/// 程序设置（统一存储在 SQLite 的 app_settings 表中）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub always_on_top: bool,
    /// 悬浮组件透明度：0.2 ~ 1.0
    pub opacity: f64,
    /// 悬浮组件宽度（逻辑像素）
    pub window_width: f64,
    /// 悬浮组件高度（逻辑像素）
    pub window_height: f64,
    pub window_x: Option<f64>,
    pub window_y: Option<f64>,
    pub theme: String,
    pub locked: bool,
    /// 桌面悬浮组件是否处于显示状态（下次启动时恢复）
    pub widget_enabled: bool,
    pub autostart: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            always_on_top: true,
            opacity: DEFAULT_OPACITY,
            window_width: DEFAULT_WINDOW_WIDTH,
            window_height: DEFAULT_WINDOW_HEIGHT,
            window_x: None,
            window_y: None,
            theme: DEFAULT_THEME.to_string(),
            locked: false,
            widget_enabled: false,
            autostart: false,
        }
    }
}

/// `save_app_settings` 的局部更新参数（未提供的字段保持不变）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsPatch {
    pub always_on_top: Option<bool>,
    pub opacity: Option<f64>,
    pub window_width: Option<f64>,
    pub window_height: Option<f64>,
    pub window_x: Option<f64>,
    pub window_y: Option<f64>,
    pub theme: Option<String>,
    pub locked: Option<bool>,
    pub widget_enabled: Option<bool>,
    pub autostart: Option<bool>,
}

/// 数据库备份文件信息
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub path: String,
    pub file_name: String,
    pub size_bytes: u64,
    /// 备份创建时间（ISO 8601 UTC）
    pub created_at: String,
}

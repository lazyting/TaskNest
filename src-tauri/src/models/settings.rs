use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const DEFAULT_THEME: &str = "light";
pub const DEFAULT_OPACITY: f64 = 0.92;
pub const DEFAULT_WINDOW_WIDTH: f64 = 320.0;
pub const DEFAULT_WINDOW_HEIGHT: f64 = 500.0;
pub const MIN_OPACITY: f64 = 0.0;
pub const MAX_OPACITY: f64 = 1.0;
pub const VALID_THEMES: [&str; 4] = ["light", "dark", "mint", "warm"];
pub const VALID_BG_FITS: [&str; 2] = ["cover", "contain"];
pub const DEFAULT_BG_OPACITY: f64 = 1.0;
pub const DEFAULT_BG_DIM: f64 = 0.3;
pub const MAX_BG_DIM: f64 = 0.9;
pub const DEFAULT_BG_FIT: &str = "cover";
pub const DEFAULT_MCP_PORT: u16 = 17321;
pub const MIN_MCP_PORT: u16 = 1024;

/// 程序设置（统一存储在 SQLite 的 app_settings 表中）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub always_on_top: bool,
    /// 悬浮组件透明度：0.0（背景完全透明，仅保留文字）~ 1.0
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
    /// 自定义背景图文件名（保存在数据目录 backgrounds/ 下，None 表示未设置）
    pub background_image: Option<String>,
    /// 背景图不透明度：0.0 ~ 1.0
    pub background_opacity: f64,
    /// 背景图主题色遮罩浓度：0.0 ~ 0.9
    pub background_dim: f64,
    /// 背景图适应方式：cover 铺满 / contain 适应
    pub background_fit: String,
    /// 是否在悬浮组件中显示背景图
    pub background_widget: bool,
    /// 是否开启本地 MCP 服务
    pub mcp_enabled: bool,
    /// MCP 服务监听端口（仅绑定 127.0.0.1）
    pub mcp_port: u16,
    /// MCP 访问令牌（Authorization: Bearer <token>）
    pub mcp_token: String,
    /// 序号默认颜色（小写 #rrggbb）；空字符串表示跟随主题强调色
    pub seq_color: String,
    /// 序号单独颜色规则：序号（正整数）→ 小写 #rrggbb；未配置的序号使用 seq_color
    pub seq_colors: BTreeMap<u64, String>,
    /// 是否开启应用内提醒弹窗
    pub reminder_popup: bool,
    /// 是否开启系统通知
    pub reminder_system_notify: bool,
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
            background_image: None,
            background_opacity: DEFAULT_BG_OPACITY,
            background_dim: DEFAULT_BG_DIM,
            background_fit: DEFAULT_BG_FIT.to_string(),
            background_widget: true,
            mcp_enabled: false,
            mcp_port: DEFAULT_MCP_PORT,
            mcp_token: String::new(),
            seq_color: String::new(),
            seq_colors: BTreeMap::new(),
            reminder_popup: true,
            reminder_system_notify: true,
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
    pub background_opacity: Option<f64>,
    pub background_dim: Option<f64>,
    pub background_fit: Option<String>,
    pub background_widget: Option<bool>,
    pub mcp_enabled: Option<bool>,
    pub mcp_port: Option<u16>,
    /// 传空字符串表示恢复为跟随主题强调色
    pub seq_color: Option<String>,
    pub seq_colors: Option<BTreeMap<u64, String>>,
    pub reminder_popup: Option<bool>,
    pub reminder_system_notify: Option<bool>,
}

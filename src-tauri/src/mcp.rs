use std::net::SocketAddr;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use axum::body::Body;
use axum::extract::{Request, State as AxumState};
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::any_service;
use axum::Router;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::schemars;
use rmcp::tool;
use rmcp::tool_router;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};
use tokio_util::sync::CancellationToken;

use crate::error::{AppError, AppResult};
use crate::models::occurrence::HistoryFilter;
use crate::models::task::{
    CreateRepeatTaskInput, CreateTaskInput, ReminderRule, RepeatRule, TaskFilter,
    UpdateRepeatRuleInput, UpdateTaskInput, REPEAT_DAILY, REPEAT_MONTHLY, REPEAT_WEEKLY,
    REPEAT_YEARLY,
};
use crate::models::subtask::UpdateSubtaskInput;
use crate::models::work_item::{
    ConvertWorkItemInput, CreateWorkItemInput, UpdateWorkItemInput, WorkItemFilter,
};
use crate::services::{repeat_service, subtask_service, task_service, work_item_service};
use crate::AppState;

// ---------------------------------------------------------------------------
// MCP 服务生命周期管理
// ---------------------------------------------------------------------------

struct RunningServer {
    port: u16,
    token: String,
    cancel: CancellationToken,
}

/// 全局 MCP 服务状态：持有当前正在运行的本地 HTTP 服务句柄
#[derive(Default)]
pub struct McpManager {
    inner: StdMutex<Option<RunningServer>>,
}

impl McpManager {
    /// 启动（或按新的端口/令牌重启）MCP 服务，仅监听 127.0.0.1
    pub fn start(&self, app: AppHandle, port: u16, token: String) -> AppResult<()> {
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let std_listener = bind_loopback(addr).map_err(|e| {
            AppError::System(format!("MCP 服务启动失败（端口 {port} 已被占用或不可用）：{e}"))
        })?;

        let cancel = CancellationToken::new();
        {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| AppError::System("MCP 服务状态锁异常".into()))?;
            if let Some(old) = guard.take() {
                old.cancel.cancel();
            }
            *guard = Some(RunningServer {
                port,
                token: token.clone(),
                cancel: cancel.clone(),
            });
        }

        tauri::async_runtime::spawn(async move {
            if let Err(e) = serve_http(std_listener, app, port, token, cancel).await {
                eprintln!("MCP 服务运行异常：{e}");
            }
        });
        Ok(())
    }

    /// 停止 MCP 服务
    pub fn stop(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(old) = guard.take() {
                old.cancel.cancel();
            }
        }
    }

    /// 当前是否正在运行，且端口与令牌匹配
    fn is_running_with(&self, port: u16, token: &str) -> bool {
        match self.inner.lock() {
            Ok(guard) => matches!(guard.as_ref(), Some(r) if r.port == port && r.token == token),
            Err(_) => false,
        }
    }
}

/// 绑定回环地址；重启服务时旧监听可能尚未释放，做短暂重试
fn bind_loopback(addr: SocketAddr) -> std::io::Result<std::net::TcpListener> {
    let mut last_err = None;
    for _ in 0..25 {
        match std::net::TcpListener::bind(addr) {
            Ok(listener) => {
                listener.set_nonblocking(true)?;
                return Ok(listener);
            }
            Err(e) => {
                last_err = Some(e);
                std::thread::sleep(Duration::from_millis(40));
            }
        }
    }
    Err(last_err.unwrap_or_else(|| std::io::Error::other("监听端口失败")))
}

/// 按当前设置同步 MCP 服务状态：关闭时停止，开启且端口/令牌变化时重启
pub fn sync_with_settings(app: &AppHandle, port: u16, token: String, enabled: bool) -> AppResult<()> {
    let manager = app.state::<McpManager>();
    if !enabled {
        manager.stop();
        return Ok(());
    }
    if manager.is_running_with(port, &token) {
        return Ok(());
    }
    manager.start(app.clone(), port, token)
}

/// 启动时 MCP 绑定端口失败（如端口被其他程序临时占用）后的后台重试：
/// 每 2 秒按最新设置重试一次，最多约 2 分钟；期间用户关闭 MCP 则立即停止。
/// 不会修改 mcp_enabled 设置，避免静默关闭用户开启的 MCP 服务。
pub fn retry_start_in_background(app: AppHandle) {
    std::thread::spawn(move || {
        for _ in 0..60 {
            std::thread::sleep(Duration::from_secs(2));
            let settings = {
                let state = app.state::<AppState>();
                let Ok(conn) = state.conn() else {
                    return;
                };
                match crate::services::settings_service::load_settings(&conn) {
                    Ok(settings) => settings,
                    Err(_) => return,
                }
            };
            if !settings.mcp_enabled {
                return;
            }
            if sync_with_settings(&app, settings.mcp_port, settings.mcp_token.clone(), true).is_ok() {
                return;
            }
        }
    });
}

async fn serve_http(
    std_listener: std::net::TcpListener,
    app: AppHandle,
    port: u16,
    token: String,
    cancel: CancellationToken,
) -> Result<(), String> {
    let listener = tokio::net::TcpListener::from_std(std_listener).map_err(|e| e.to_string())?;
    let mut config = StreamableHttpServerConfig::default();
    // 简单请求直接返回 JSON（需要流式时 rmcp 会自动回退到 SSE）
    config.json_response = true;
    config.cancellation_token = cancel.clone();
    config.allowed_hosts = vec![
        "localhost".into(),
        "127.0.0.1".into(),
        format!("127.0.0.1:{port}"),
        "::1".into(),
    ];
    // 拒绝携带 Origin 的浏览器请求，防 DNS rebinding
    let config = config.enforce_origin_validation();

    let service = StreamableHttpService::new(
        move || Ok(TaskNestMcp::new(app.clone())),
        Arc::new(LocalSessionManager::default()),
        config,
    );

    let router = Router::new()
        .route("/mcp", any_service(service))
        .layer(middleware::from_fn_with_state(Arc::new(token), auth_middleware));

    let shutdown = {
        let cancel = cancel.clone();
        async move { cancel.cancelled().await }
    };
    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown)
        .await
        .map_err(|e| e.to_string())
}

/// 访问令牌校验：`Authorization: Bearer <token>`，兼容 `?token=<token>`
async fn auth_middleware(
    AxumState(expected): AxumState<Arc<String>>,
    req: Request,
    next: Next,
) -> Response {
    let header_ok = req
        .headers()
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| {
            value
                .strip_prefix("Bearer ")
                .or_else(|| value.strip_prefix("bearer "))
        })
        .map(|value| value.trim() == expected.as_str())
        .unwrap_or(false);
    let query_token = format!("token={}", expected.as_str());
    let query_ok = req
        .uri()
        .query()
        .map(|query| query.split('&').any(|pair| pair == query_token))
        .unwrap_or(false);
    if header_ok || query_ok {
        next.run(req).await
    } else {
        Response::builder()
            .status(StatusCode::UNAUTHORIZED)
            .body(Body::from("Unauthorized: invalid or missing MCP token"))
            .unwrap_or_else(|_| Response::new(Body::from("Unauthorized")))
    }
}

// ---------------------------------------------------------------------------
// MCP 工具服务
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct TaskNestMcp {
    app: AppHandle,
}

fn pretty<T: serde::Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string_pretty(value).map_err(|e| format!("序列化结果失败：{e}"))
}

impl TaskNestMcp {
    fn new(app: AppHandle) -> Self {
        Self { app }
    }

    fn emit(&self, event: &str, payload: Value) {
        let _ = self.app.emit(event, payload);
    }
}

// ---------------- 参数定义 ----------------

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default)]
struct ListTasksParams {
    /// 任务类型筛选：0 普通待办，1 周期任务；不填为全部
    task_type: Option<i64>,
    /// 状态筛选：0 待办，1 已完成，2 已取消；普通待办匹配其执行记录，周期任务匹配今日执行记录
    status: Option<i64>,
    /// 在标题与描述中模糊搜索的关键词
    search: Option<String>,
    /// 是否按日期筛选：true 只看无日期的普通待办（未安排）；false 排除无日期待办；不填为全部
    undated: Option<bool>,
    /// 是否按手动进行中筛选：true 只看已手动开始（start_task）且仍为待办的普通待办；false 排除进行中；不填为全部（周期任务不会处于进行中）
    in_progress: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TaskIdParams {
    /// 任务 ID
    id: i64,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default)]
struct HistoryParams {
    /// 任务 ID（可不填）
    task_id: Option<i64>,
    /// 起始计划日期 YYYY-MM-DD（含当天，可不填）
    from_date: Option<String>,
    /// 结束计划日期 YYYY-MM-DD（含当天，可不填）
    to_date: Option<String>,
    /// 状态：0 待办，1 已完成，2 已取消（可不填）
    status: Option<i64>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct CalendarParams {
    /// 年份，例如 2026
    year: i32,
    /// 月份 1-12
    month: u32,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct DateParams {
    /// 日期 YYYY-MM-DD
    date: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct CreateTaskParams {
    /// 任务名称
    title: String,
    /// 任务描述（可选）
    description: Option<String>,
    /// 计划日期 YYYY-MM-DD（本地日期，可选；不填或空字符串表示无日期待办 / 未安排）
    plan_date: Option<String>,
    /// 计划时间 HH:MM（可选，需先有计划日期）
    plan_time: Option<String>,
    /// 截止日期 YYYY-MM-DD（可选；需先有计划日期；不填不判断延期；只填日期不填时间按当天 23:59:59 截止）
    due_date: Option<String>,
    /// 截止时间 HH:MM（可选，需与 due_date 一起设置）
    due_time: Option<String>,
    /// 提醒规则（可选）：{"type":"before_due","minutes_before":30} 表示截止前 30 分钟提醒（需有明确截止时间）；{"type":"at_time","days_before":1,"time":"09:00"} 表示提前 1 天 09:00 提醒（需有计划日期）
    reminder: Option<Value>,
    /// 子项标题列表（可选，一层子项，例如 ["订机票", "订酒店"]）
    subtasks: Option<Vec<String>>,
}

fn deserialize_present_value<'de, D>(deserializer: D) -> Result<Option<Value>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Value::deserialize(deserializer).map(Some)
}

fn parse_reminder_value(value: Value) -> Result<ReminderRule, String> {
    serde_json::from_value::<ReminderRule>(value).map_err(|e| format!("reminder 格式无效：{e}"))
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default)]
struct UpdateTaskParams {
    /// 任务 ID
    id: i64,
    /// 新标题（不填保持原值）
    title: Option<String>,
    /// 新描述（不填保持原值）
    description: Option<String>,
    /// 普通待办：新计划日期 YYYY-MM-DD（不填保持原值；传空字符串表示改为无日期待办 / 未安排，同时清除截止日期与时间）
    plan_date: Option<String>,
    /// 普通待办：新计划时间 HH:MM
    plan_time: Option<String>,
    /// 普通待办：新截止日期 YYYY-MM-DD；传空字符串表示清除截止日期
    due_date: Option<String>,
    /// 普通待办：新截止时间 HH:MM；传空字符串表示只按截止日期 23:59:59 计算
    due_time: Option<String>,
    /// 周期任务：新默认截止时间 HH:MM；传空字符串表示按当天 23:59:59
    default_due_time: Option<String>,
    /// 周期任务：新结束日期 YYYY-MM-DD（含当天）；传空字符串表示清除结束日期
    end_date: Option<String>,
    /// 提醒规则：省略保持原值；传 null 清除提醒；对象则替换为新规则（格式同 create_task 的 reminder）
    #[serde(default, deserialize_with = "deserialize_present_value")]
    reminder: Option<Value>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct CreateSubtaskParams {
    /// 待办（普通任务）ID
    task_id: i64,
    /// 子项标题
    title: String,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default)]
struct UpdateSubtaskParams {
    /// 子项 ID
    id: i64,
    /// 新标题（不填保持原值）
    title: Option<String>,
    /// 新的完成状态（不填保持原值）；勾选全部子项会自动完成待办，对已完成待办取消勾选会重新打开
    done: Option<bool>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct SubtaskIdParams {
    /// 子项 ID
    id: i64,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct CreateRepeatTaskParams {
    /// 任务名称
    title: String,
    /// 任务描述（可选）
    description: Option<String>,
    /// 周期规则 JSON，例如：
    /// 每天 {"type":"daily"}
    /// 每周 {"type":"weekly","weekdays":[1,3,5]}（1=周一 … 7=周日）
    /// 每月 {"type":"monthly","days":[1,15]}（最多 5 个日期）
    /// 每年 {"type":"yearly","dates":[{"month":1,"day":1},{"month":8,"day":15,"calendar":"lunar"}]}（最多 5 条，calendar 可选 solar/lunar）
    repeat_rule: Value,
    /// 重复类型：1 每天，2 每周，3 每月，4 每年；不填则根据 repeat_rule.type 自动推断
    repeat_type: Option<i64>,
    /// 开始日期 YYYY-MM-DD（本地日期）
    start_date: String,
    /// 结束日期 YYYY-MM-DD（含当天，可选；不填表示长期重复）
    end_date: Option<String>,
    /// 默认截止时间 HH:MM（可选；不填按当天 23:59:59）
    default_due_time: Option<String>,
    /// 提醒规则（可选）：{"type":"before_due","minutes_before":30} 表示每次截止前 30 分钟提醒（需填写默认截止时间）；{"type":"at_time","days_before":1,"time":"09:00"} 表示提前 1 天 09:00 提醒
    reminder: Option<Value>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct UpdateRepeatRuleParams {
    /// 周期任务 ID
    id: i64,
    /// 周期规则 JSON（与创建周期任务相同的格式）
    repeat_rule: Value,
    /// 重复类型：1 每天，2 每周，3 每月，4 每年；不填则根据 repeat_rule.type 自动推断
    repeat_type: Option<i64>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct OccurrenceIdParams {
    /// 执行记录 ID（来自 get_today_tasks / get_task_history 等返回结果中的 id）
    id: i64,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct TaskIdOnlyParams {
    /// 任务 ID
    task_id: i64,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default)]
struct ListWorkItemsParams {
    /// 清单类型：0 问题跟进，1 想法清单；不填返回全部
    kind: Option<i64>,
    /// 状态筛选（问题：0 待处理 1 处理中 2 已解决 3 已关闭；想法：0 考虑中 1 计划做 2 进行中 3 完成了 4 先放着）
    status: Option<i64>,
    /// 优先级筛选：0 低，1 中，2 高，3 紧急
    priority: Option<i64>,
    /// 在标题与描述中模糊搜索的关键词
    search: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct WorkItemIdParams {
    /// 清单条目 ID
    id: i64,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct CreateWorkItemParams {
    /// 清单类型：0 问题跟进，1 想法清单
    kind: i64,
    /// 标题
    title: String,
    /// 详细描述（可选）
    description: Option<String>,
    /// 优先级：0 低，1 中（默认），2 高，3 紧急
    priority: Option<i64>,
    /// 状态（按 kind 取值）：问题 0 待处理（默认）1 处理中 2 已解决 3 已关闭；想法 0 考虑中（默认）1 计划做 2 进行中 3 完成了 4 先放着
    status: Option<i64>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default)]
struct UpdateWorkItemParams {
    /// 清单条目 ID
    id: i64,
    /// 新标题（不填保持原值）
    title: Option<String>,
    /// 新描述（不填保持原值；传空字符串表示清空）
    description: Option<String>,
    /// 新优先级：0 低，1 中，2 高，3 紧急（不填保持原值）
    priority: Option<i64>,
    /// 新状态（不填保持原值）；进入已解决/已关闭/已完成/已搁置时记录结束时间，重新打开时清空
    status: Option<i64>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default)]
struct ConvertWorkItemToTaskParams {
    /// 清单条目 ID（想法或问题）
    work_item_id: i64,
    /// 待办标题（不填沿用条目标题）
    title: Option<String>,
    /// 待办描述（不填沿用条目描述）
    description: Option<String>,
    /// 计划日期 YYYY-MM-DD（本地日期，可选；不填或空字符串表示无日期待办 / 未安排）
    plan_date: Option<String>,
    /// 计划时间 HH:MM（可选，需先有计划日期）
    plan_time: Option<String>,
    /// 截止日期 YYYY-MM-DD（可选；需先有计划日期；不填不判断延期；只填日期不填时间按当天 23:59:59 截止）
    due_date: Option<String>,
    /// 截止时间 HH:MM（可选，需与 due_date 一起设置）
    due_time: Option<String>,
    /// 提醒规则（可选，格式同 create_task 的 reminder）
    reminder: Option<Value>,
    /// 子项标题列表：不填或 null 时解析条目描述中以 `- `、`* `、`• ` 开头的行（每行截断到 200 字、最多 50 条，说明行与备注行不算）；传入数组（可为空）则完全以传入为准
    subtasks: Option<Vec<String>>,
}

fn parse_repeat_rule(raw: Value, provided_type: Option<i64>) -> Result<(RepeatRule, i64), String> {
    let inferred = raw
        .get("type")
        .and_then(|v| v.as_str())
        .and_then(|t| match t {
            "daily" => Some(REPEAT_DAILY),
            "weekly" => Some(REPEAT_WEEKLY),
            "monthly" => Some(REPEAT_MONTHLY),
            "yearly" => Some(REPEAT_YEARLY),
            _ => None,
        });
    let rule: RepeatRule =
        serde_json::from_value(raw).map_err(|e| format!("repeat_rule 格式无效：{e}"))?;
    let repeat_type = provided_type
        .or(inferred)
        .ok_or_else(|| "无法识别 repeat_rule.type，请提供 repeat_type".to_string())?;
    Ok((rule, repeat_type))
}

#[tool_router]
impl TaskNestMcp {
    #[tool(description = "获取今日待办与逾期未完成记录及今日进度。返回 today（今日任务）、overdue（逾期未完成）和 progress（今日进度）。")]
    fn get_today_tasks(&self) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let res = task_service::get_today_tasks(&state).map_err(|e| e.to_string())?;
        pretty(&res)
    }

    #[tool(description = "查询任务列表（普通待办与周期任务模板），支持按任务类型、状态、关键词和是否无日期筛选。普通待办返回中包含子项列表（subtasks）。")]
    fn list_tasks(&self, Parameters(p): Parameters<ListTasksParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let filter = TaskFilter {
            status: p.status,
            task_type: p.task_type,
            search: p.search,
            undated: p.undated,
            in_progress: p.in_progress,
        };
        let res = task_service::get_tasks(&state, Some(filter)).map_err(|e| e.to_string())?;
        pretty(&res)
    }

    #[tool(description = "查询当前处于「进行中」的事项：tasks 为已手动开始（start_task）且仍为待办的普通待办（含 startedAt 开始时间、子项进度 subtasks、描述等）；workItems 为问题跟进中「处理中」与想法清单中「进行中」的条目（含关联待办 linkedTasks）。待办的进行中只能手动开始，不会按计划时间自动进入；已逾期的进行中待办会同时带 overdueState=overdue。")]
    fn list_in_progress(&self) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let tasks = task_service::list_in_progress_tasks(&state).map_err(|e| e.to_string())?;
        let work_items = {
            let conn = state.conn().map_err(|e| e.to_string())?;
            let mut items = work_item_service::list_work_items(
                &conn,
                Some(WorkItemFilter {
                    kind: Some(0),    // 问题跟进
                    status: Some(1),  // 处理中
                    priority: None,
                    search: None,
                }),
            )
            .map_err(|e| e.to_string())?;
            let mut ideas = work_item_service::list_work_items(
                &conn,
                Some(WorkItemFilter {
                    kind: Some(1),    // 想法清单
                    status: Some(2),  // 进行中
                    priority: None,
                    search: None,
                }),
            )
            .map_err(|e| e.to_string())?;
            items.append(&mut ideas);
            items
        };
        pretty(&json!({ "tasks": tasks, "workItems": work_items }))
    }

    #[tool(description = "手动开始一个普通待办（标记为进行中，记录开始时间为当前时间；已开始时重复调用保持原开始时间不变）。仅普通待办且状态为待办时可用。进行中必须手动开始，不会因为到了计划时间自动进入；不想继续时用 pause_task 退出。应用锁定状态下会拒绝写入。")]
    fn start_task(&self, Parameters(p): Parameters<TaskIdOnlyParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let occurrence_id = {
            let conn = state.conn().map_err(|e| e.to_string())?;
            task_service::normal_occurrence_id(&conn, p.task_id).map_err(|e| e.to_string())?
        };
        let occ =
            task_service::start_occurrence(&state, occurrence_id).map_err(|e| e.to_string())?;
        self.emit(
            "task:updated",
            json!({ "taskId": occ.task_id, "occurrenceId": occ.id }),
        );
        pretty(&occ)
    }

    #[tool(description = "暂停一个进行中的普通待办：清空开始时间并回到普通待办（计划/截止/子项保持不变），之后需要再次 start_task 才会重新进入进行中。应用锁定状态下会拒绝写入。")]
    fn pause_task(&self, Parameters(p): Parameters<TaskIdOnlyParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let occurrence_id = {
            let conn = state.conn().map_err(|e| e.to_string())?;
            task_service::normal_occurrence_id(&conn, p.task_id).map_err(|e| e.to_string())?
        };
        let occ =
            task_service::pause_occurrence(&state, occurrence_id).map_err(|e| e.to_string())?;
        self.emit(
            "task:updated",
            json!({ "taskId": occ.task_id, "occurrenceId": occ.id }),
        );
        pretty(&occ)
    }

    #[tool(description = "按 ID 查询单个任务模板的详细信息（含周期规则、计划/截止日期时间等）。")]
    fn get_task(&self, Parameters(p): Parameters<TaskIdParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let conn = state.conn().map_err(|e| e.to_string())?;
        let res = task_service::get_task_by_id(&conn, p.id).map_err(|e| e.to_string())?;
        pretty(&res)
    }

    #[tool(description = "查询历史执行记录（最多返回 1000 条，按计划日期倒序），可按任务、日期范围和状态筛选。无日期待办不进入历史记录。")]
    fn get_task_history(&self, Parameters(p): Parameters<HistoryParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let filter = HistoryFilter {
            task_id: p.task_id,
            from_date: p.from_date,
            to_date: p.to_date,
            status: p.status,
        };
        let res = task_service::get_task_history(&state, Some(filter)).map_err(|e| e.to_string())?;
        pretty(&res)
    }

    #[tool(description = "按月查询日历每日汇总（含农历信息、每日完成/待办/取消数量）。")]
    fn get_calendar_summary(&self, Parameters(p): Parameters<CalendarParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let res = task_service::get_calendar_summary(&state, p.year, p.month)
            .map_err(|e| e.to_string())?;
        pretty(&res)
    }

    #[tool(description = "查询指定日期（YYYY-MM-DD）的全部执行记录。")]
    fn get_occurrences_by_date(&self, Parameters(p): Parameters<DateParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let res = task_service::get_occurrences_by_date(&state, &p.date)
            .map_err(|e| e.to_string())?;
        pretty(&res)
    }

    #[tool(description = "创建普通待办（不填 plan_date 表示无日期待办 / 未安排，不进今日任务与日历也不会逾期；可附带一层子项 subtasks，最多 50 条、每条 ≤ 200 字）。普通待办的开始时间（plan_date + 可选 plan_time）必须不早于当前时间：填了 plan_time 时精确到分钟比较，只填 plan_date 时今天及以后允许。只填截止日期不填截止时间时默认按当天 23:59:59 截止；应用锁定状态下会拒绝写入。")]
    fn create_task(&self, Parameters(p): Parameters<CreateTaskParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let reminder = match p.reminder {
            None | Some(Value::Null) => None,
            Some(value) => Some(parse_reminder_value(value)?),
        };
        let input = CreateTaskInput {
            title: p.title,
            description: p.description,
            plan_date: p.plan_date,
            plan_time: p.plan_time,
            due_date: p.due_date,
            due_time: p.due_time,
            reminder,
            subtasks: p.subtasks.unwrap_or_default(),
        };
        let task = task_service::create_task(&state, input).map_err(|e| e.to_string())?;
        self.emit("task:created", json!({ "taskId": task.id }));
        pretty(&task)
    }

    #[tool(description = "修改任务：普通待办可修改标题、描述、计划日期/时间、截止日期/时间（plan_date 传空字符串改为无日期待办并清空截止时间）；周期任务可修改标题、描述、默认截止时间、结束日期。普通待办改动开始时间（plan_date / plan_time）时必须不早于当前时间（填了 plan_time 精确到分钟，只填日期今天及以后允许）；未改动开始时间则放行。未提供的字段保持原值；reminder 可省略（保持原值）、传 null（清除提醒）或传对象（替换规则）；子项请使用 create_subtask / update_subtask / delete_subtask。")]
    fn update_task(&self, Parameters(p): Parameters<UpdateTaskParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let existing = {
            let conn = state.conn().map_err(|e| e.to_string())?;
            task_service::get_task_by_id(&conn, p.id).map_err(|e| e.to_string())?
        };
        let reminder = match p.reminder {
            None => existing.reminder.clone(),
            Some(Value::Null) => None,
            Some(value) => Some(parse_reminder_value(value)?),
        };
        let input = if existing.task_type == crate::models::task::TASK_TYPE_NORMAL {
            let clears_plan_date = matches!(&p.plan_date, Some(s) if s.trim().is_empty());
            let plan_date: Option<String> = match p.plan_date {
                Some(s) if s.trim().is_empty() => None,
                Some(s) => Some(s),
                None => existing.start_date.clone(),
            };
            let due_date = match p.due_date {
                Some(s) if s.trim().is_empty() => None,
                Some(s) => Some(s),
                None if clears_plan_date => None,
                None => existing.due_date.clone(),
            };
            let mut due_time = match p.due_time {
                Some(s) if s.trim().is_empty() => None,
                Some(s) => Some(s),
                None if clears_plan_date => None,
                None => existing.due_time.clone(),
            };
            // 清空截止日期（或清空计划日期）时同时清空截止时间，避免"设置了时间但无日期"的校验错误
            if due_date.is_none() {
                due_time = None;
            }
            let plan_time = if clears_plan_date {
                Some(String::new())
            } else {
                Some(p.plan_time.unwrap_or_else(|| existing.plan_time.clone().unwrap_or_default()))
            };
            UpdateTaskInput {
                id: existing.id,
                title: p.title.unwrap_or_else(|| existing.title.clone()),
                description: Some(p.description.unwrap_or_else(|| existing.description.clone())),
                plan_date,
                plan_time,
                due_date,
                due_time,
                default_due_time: None,
                end_date: None,
                reminder,
                subtasks: None,
            }
        } else {
            let end_date = match p.end_date {
                Some(s) if s.trim().is_empty() => None,
                Some(s) => Some(s),
                None => existing.end_date.clone(),
            };
            let default_due_time = match p.default_due_time {
                Some(s) if s.trim().is_empty() => None,
                Some(s) => Some(s),
                None => existing.default_due_time.clone(),
            };
            UpdateTaskInput {
                id: existing.id,
                title: p.title.unwrap_or_else(|| existing.title.clone()),
                description: Some(p.description.unwrap_or_else(|| existing.description.clone())),
                plan_date: None,
                plan_time: None,
                due_date: None,
                due_time: None,
                default_due_time,
                end_date,
                reminder,
                subtasks: None,
            }
        };
        // 兼容空 plan_time 清空逻辑：normalize_time 将空串视为 None
        let task = task_service::update_task(&state, input).map_err(|e| e.to_string())?;
        self.emit("task:updated", json!({ "taskId": task.id }));
        pretty(&task)
    }

    #[tool(description = "删除任务（周期任务会连同全部历史执行记录一起删除）。应用锁定状态下会拒绝写入。")]
    fn delete_task(&self, Parameters(p): Parameters<TaskIdParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        task_service::delete_task(&state, p.id).map_err(|e| e.to_string())?;
        self.emit("task:deleted", json!({ "taskId": p.id }));
        pretty(&json!({ "deleted": true, "task_id": p.id }))
    }

    #[tool(description = "把一条执行记录标记为已完成（记录当前时间为完成时间，并由后端判断提前/按时/延期）。")]
    fn complete_occurrence(&self, Parameters(p): Parameters<OccurrenceIdParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let occ = task_service::complete_occurrence(&state, p.id).map_err(|e| e.to_string())?;
        self.emit(
            "task:completed",
            json!({ "occurrenceId": occ.id, "taskId": occ.task_id }),
        );
        pretty(&occ)
    }

    #[tool(description = "取消完成，把执行记录恢复为待办并清空完成时间。")]
    fn undo_occurrence(&self, Parameters(p): Parameters<OccurrenceIdParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let occ = task_service::undo_occurrence(&state, p.id).map_err(|e| e.to_string())?;
        self.emit(
            "task:updated",
            json!({ "occurrenceId": occ.id, "taskId": occ.task_id }),
        );
        pretty(&occ)
    }

    #[tool(description = "取消任务：把执行记录状态置为已取消（不同于删除），之后可恢复为待办。")]
    fn cancel_occurrence(&self, Parameters(p): Parameters<OccurrenceIdParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let occ = task_service::cancel_occurrence(&state, p.id).map_err(|e| e.to_string())?;
        self.emit(
            "task:updated",
            json!({ "occurrenceId": occ.id, "taskId": occ.task_id }),
        );
        pretty(&occ)
    }

    #[tool(description = "创建周期任务并补齐从开始日期到今天的执行记录。repeat_rule 为规则 JSON（daily/weekly/monthly/yearly，支持公历与农历）。")]
    fn create_repeat_task(&self, Parameters(p): Parameters<CreateRepeatTaskParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let (rule, repeat_type) = parse_repeat_rule(p.repeat_rule, p.repeat_type)?;
        let reminder = match p.reminder {
            None | Some(Value::Null) => None,
            Some(value) => Some(parse_reminder_value(value)?),
        };
        let input = CreateRepeatTaskInput {
            title: p.title,
            description: p.description,
            repeat_type,
            repeat_rule: rule,
            start_date: p.start_date,
            end_date: p.end_date,
            default_due_time: p.default_due_time,
            reminder,
        };
        let task = repeat_service::create_repeat_task(&state, input).map_err(|e| e.to_string())?;
        self.emit("task:created", json!({ "taskId": task.id }));
        pretty(&task)
    }

    #[tool(description = "修改周期任务的重复规则（只影响未来尚未生成的记录，不改动历史记录）。")]
    fn update_repeat_rule(&self, Parameters(p): Parameters<UpdateRepeatRuleParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let (rule, repeat_type) = parse_repeat_rule(p.repeat_rule, p.repeat_type)?;
        let input = UpdateRepeatRuleInput {
            id: p.id,
            repeat_type,
            repeat_rule: rule,
        };
        let task = repeat_service::update_repeat_rule(&state, input).map_err(|e| e.to_string())?;
        self.emit("task:updated", json!({ "taskId": task.id }));
        pretty(&task)
    }

    #[tool(description = "暂停周期任务：保留历史记录，暂停期间不再生成新的执行记录。")]
    fn pause_repeat_task(&self, Parameters(p): Parameters<TaskIdParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let task = repeat_service::pause_task(&state, p.id).map_err(|e| e.to_string())?;
        self.emit("task:updated", json!({ "taskId": task.id }));
        pretty(&task)
    }

    #[tool(description = "恢复已暂停的周期任务：暂停期间的日期不补生成，从恢复当天继续生成记录。")]
    fn resume_repeat_task(&self, Parameters(p): Parameters<TaskIdParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let task = repeat_service::resume_task(&state, p.id).map_err(|e| e.to_string())?;
        self.emit("task:updated", json!({ "taskId": task.id }));
        pretty(&task)
    }

    #[tool(description = "查询周期任务统计：完成率、当前连续完成、最长连续、按时率、提前/按时/延期/逾期次数等。")]
    fn get_repeat_statistics(&self, Parameters(p): Parameters<TaskIdOnlyParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let res = repeat_service::get_repeat_statistics(&state, p.task_id)
            .map_err(|e| e.to_string())?;
        pretty(&res)
    }

    #[tool(description = "查询问题跟进 / 想法清单条目，支持按类型（0 问题跟进，1 想法清单）、状态、优先级和关键词筛选。未结束的排在前面，并按优先级与最近更新排序。每条包含 linkedTasks（已由本条转出的待办：id、标题、状态、计划日期）。")]
    fn list_work_items(&self, Parameters(p): Parameters<ListWorkItemsParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let conn = state.conn().map_err(|e| e.to_string())?;
        let filter = WorkItemFilter {
            kind: p.kind,
            status: p.status,
            priority: p.priority,
            search: p.search,
        };
        let res = work_item_service::list_work_items(&conn, Some(filter))
            .map_err(|e| e.to_string())?;
        pretty(&res)
    }

    #[tool(description = "按 ID 查询单条问题跟进 / 想法清单条目（含 linkedTasks 已转出的待办）。")]
    fn get_work_item(&self, Parameters(p): Parameters<WorkItemIdParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let conn = state.conn().map_err(|e| e.to_string())?;
        let res = work_item_service::get_work_item(&conn, p.id).map_err(|e| e.to_string())?;
        pretty(&res)
    }

    #[tool(description = "新建问题跟进或想法清单条目。kind：0 问题跟进，1 想法清单；priority：0 低 1 中（默认）2 高 3 紧急；应用锁定状态下会拒绝写入。描述书写约定（供 convert_work_item_to_task 默认解析子项）：每条具体要点单独一行以 `- ` 开头，来源说明（如「合并原 …：」）与备注用普通行、不要加 `- `。")]
    fn create_work_item(&self, Parameters(p): Parameters<CreateWorkItemParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let input = CreateWorkItemInput {
            kind: p.kind,
            title: p.title,
            description: p.description,
            priority: p.priority,
            status: p.status,
        };
        let item = work_item_service::create_work_item(&state, input).map_err(|e| e.to_string())?;
        self.emit("work_item:created", json!({ "itemId": item.id, "kind": item.kind }));
        pretty(&item)
    }

    #[tool(description = "修改问题跟进 / 想法清单条目：可修改标题、描述、优先级、状态，未提供的字段保持原值；进入已解决/已关闭/完成了/先放着时记录结束时间，重新打开时清空。应用锁定状态下会拒绝写入。描述书写约定同 create_work_item：每条具体要点单独一行以 `- ` 开头，来源说明与备注用普通行。")]
    fn update_work_item(&self, Parameters(p): Parameters<UpdateWorkItemParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let existing = {
            let conn = state.conn().map_err(|e| e.to_string())?;
            work_item_service::get_work_item(&conn, p.id).map_err(|e| e.to_string())?
        };
        let input = UpdateWorkItemInput {
            id: existing.id,
            title: p.title.unwrap_or(existing.title),
            description: p.description,
            priority: p.priority,
            status: p.status,
        };
        let item = work_item_service::update_work_item(&state, input).map_err(|e| e.to_string())?;
        self.emit("work_item:updated", json!({ "itemId": item.id, "kind": item.kind }));
        pretty(&item)
    }

    #[tool(description = "删除一条问题跟进 / 想法清单条目（无法恢复）。已由该条目转出的待办会保留，其来源关联自动清空。应用锁定状态下会拒绝写入。")]
    fn delete_work_item(&self, Parameters(p): Parameters<WorkItemIdParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let item = work_item_service::delete_work_item(&state, p.id).map_err(|e| e.to_string())?;
        self.emit("work_item:deleted", json!({ "itemId": item.id, "kind": item.kind }));
        pretty(&json!({ "deleted": true, "id": item.id, "kind": item.kind }))
    }

    #[tool(description = "把一条想法 / 问题清单条目转为普通待办并建立关联（一条条目可转多条待办；不改变条目状态）。title、description 不传则沿用条目原值；subtasks 不传或传 null 时解析条目描述中以 `- `、`* `、`• ` 开头的行作为子项（每行截断到 200 字、最多 50 条，说明行与备注行不算），传入数组（可为空）则完全以传入为准（推荐由 agent 把需求改写成可执行步骤，如「将 X 合入 main」「部署并重启」「验收：…」）。不填 plan_date 即无日期待办；开始时间须不早于当前时间；其余日期与提醒字段同 create_task。应用锁定状态下会拒绝写入。")]
    fn convert_work_item_to_task(
        &self,
        Parameters(p): Parameters<ConvertWorkItemToTaskParams>,
    ) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let item = {
            let conn = state.conn().map_err(|e| e.to_string())?;
            work_item_service::get_work_item(&conn, p.work_item_id).map_err(|e| e.to_string())?
        };
        let reminder = match p.reminder {
            None | Some(Value::Null) => None,
            Some(value) => Some(parse_reminder_value(value)?),
        };
        let input = ConvertWorkItemInput {
            work_item_id: p.work_item_id,
            title: p.title,
            description: p.description,
            plan_date: p.plan_date,
            plan_time: p.plan_time,
            due_date: p.due_date,
            due_time: p.due_time,
            reminder,
            subtasks: p.subtasks,
        };
        let task = work_item_service::convert_work_item_to_task(&state, input)
            .map_err(|e| e.to_string())?;
        self.emit("task:created", json!({ "taskId": task.id }));
        self.emit(
            "work_item:updated",
            json!({ "itemId": item.id, "kind": item.kind }),
        );
        pretty(&task)
    }

    #[tool(description = "查询某个普通待办（一层子项）的全部子项及其完成状态。周期任务暂不支持子项。")]
    fn list_subtasks(&self, Parameters(p): Parameters<TaskIdOnlyParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let conn = state.conn().map_err(|e| e.to_string())?;
        let res = subtask_service::list_subtasks(&conn, p.task_id).map_err(|e| e.to_string())?;
        pretty(&res)
    }

    #[tool(description = "为普通待办追加一个子项（一层子项，追加到末尾）。应用锁定状态下会拒绝写入。")]
    fn create_subtask(&self, Parameters(p): Parameters<CreateSubtaskParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let subtask = subtask_service::create_subtask(&state, p.task_id, p.title)
            .map_err(|e| e.to_string())?;
        self.emit(
            "task:updated",
            json!({ "taskId": subtask.task_id, "occurrenceId": subtask.occurrence_id }),
        );
        pretty(&subtask)
    }

    #[tool(description = "修改子项标题和 / 或完成状态（未提供的字段保持原值）。勾选后若所有子项都完成会自动完成待办；对已完成待办取消勾选子项会重新打开待办。应用锁定状态下会拒绝写入。")]
    fn update_subtask(&self, Parameters(p): Parameters<UpdateSubtaskParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let input = UpdateSubtaskInput {
            id: p.id,
            title: p.title,
            is_done: p.done,
        };
        let result = subtask_service::update_subtask(&state, input).map_err(|e| e.to_string())?;
        let event = if result.completed_parent {
            "task:completed"
        } else {
            "task:updated"
        };
        self.emit(
            event,
            json!({ "taskId": result.task_id, "occurrenceId": result.occurrence_id }),
        );
        pretty(&result)
    }

    #[tool(description = "删除一个子项（不会改变父任务完成状态）。应用锁定状态下会拒绝写入。")]
    fn delete_subtask(&self, Parameters(p): Parameters<SubtaskIdParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let subtask = subtask_service::delete_subtask(&state, p.id).map_err(|e| e.to_string())?;
        self.emit(
            "task:updated",
            json!({ "taskId": subtask.task_id, "occurrenceId": subtask.occurrence_id }),
        );
        pretty(&json!({ "deleted": true, "id": subtask.id }))
    }
}

#[rmcp::tool_handler(
    name = "tasknest",
    instructions = "待办清单（TaskNest）本地 MCP 服务：可读取今日/所有/周期任务、日历与历史记录，以及问题跟进 / 想法清单，并创建、修改、完成、取消、删除任务与清单条目；普通待办支持无日期（未安排）与一层子项，清单条目可通过 convert_work_item_to_task 转为待办并建立关联。日期使用本地日期 YYYY-MM-DD，时间使用 HH:MM。普通待办的开始时间（计划日期 + 可选计划时间）必须不早于当前时间：填了计划时间按分钟比较，只填日期时今天及以后允许。待办「进行中」只能手动开始（start_task 记录开始时间；pause_task 退出），不会按计划时间或子项进度自动进入；查询进行中的事项用 list_in_progress（待办 + 清单），也可用 list_tasks 的 in_progress 参数筛选待办；逾期的进行中待办 overdueState 为 overdue。清单描述书写约定：每条具体要点单独一行以 `- ` 开头，来源说明（如「合并原 …：」）与备注用普通行、不要加 `- `；转待办时默认把 `- `、`* `、`• ` 开头的行解析为待办子项（每行截断到 200 字、最多 50 条），显式传入 subtasks 则以传入为准。应用处于锁定状态时写操作会被拒绝。"
)]
impl rmcp::ServerHandler for TaskNestMcp {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reminder_params_omitted_null_and_value() {
        let omitted: UpdateTaskParams = serde_json::from_str(r#"{"id": 1}"#).unwrap();
        assert!(omitted.reminder.is_none());

        let cleared: UpdateTaskParams =
            serde_json::from_str(r#"{"id": 1, "reminder": null}"#).unwrap();
        assert_eq!(cleared.reminder, Some(Value::Null));

        let set: UpdateTaskParams = serde_json::from_str(
            r#"{"id": 1, "reminder": {"type": "before_due", "minutes_before": 30}}"#,
        )
        .unwrap();
        assert_eq!(
            parse_reminder_value(set.reminder.unwrap()).unwrap(),
            ReminderRule::BeforeDue { minutes_before: 30 }
        );

        let create: CreateTaskParams = serde_json::from_str(
            r#"{"title": "任务", "reminder": {"type": "at_time", "days_before": 1, "time": "09:00"}}"#,
        )
        .unwrap();
        assert_eq!(
            parse_reminder_value(create.reminder.unwrap()).unwrap(),
            ReminderRule::AtTime {
                days_before: 1,
                time: "09:00".into()
            }
        );

        let repeat: CreateRepeatTaskParams = serde_json::from_str(
            r#"{"title": "周期", "start_date": "2026-12-30", "repeat_rule": {"type": "daily"}, "reminder": {"type": "before_due", "minutes_before": 15}}"#,
        )
        .unwrap();
        assert_eq!(
            parse_reminder_value(repeat.reminder.unwrap()).unwrap(),
            ReminderRule::BeforeDue { minutes_before: 15 }
        );

        assert!(parse_reminder_value(serde_json::json!({"type": "unknown"})).is_err());
    }
}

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
    CreateRepeatTaskInput, CreateTaskInput, RepeatRule, TaskFilter, UpdateRepeatRuleInput,
    UpdateTaskInput, REPEAT_DAILY, REPEAT_MONTHLY, REPEAT_WEEKLY, REPEAT_YEARLY,
};
use crate::services::{repeat_service, task_service};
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
    /// 计划日期 YYYY-MM-DD（本地日期，必填）
    plan_date: String,
    /// 计划时间 HH:MM（可选）
    plan_time: Option<String>,
    /// 截止日期 YYYY-MM-DD（可选；不填不判断延期；只填日期不填时间按当天 23:59:59 截止）
    due_date: Option<String>,
    /// 截止时间 HH:MM（可选，需与 due_date 一起设置）
    due_time: Option<String>,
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
    /// 普通待办：新计划日期 YYYY-MM-DD（不填保持原值）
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

    #[tool(description = "查询任务列表（普通待办与周期任务模板），支持按任务类型、状态和关键词筛选。")]
    fn list_tasks(&self, Parameters(p): Parameters<ListTasksParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let filter = TaskFilter {
            status: p.status,
            task_type: p.task_type,
            search: p.search,
        };
        let res = task_service::get_tasks(&state, Some(filter)).map_err(|e| e.to_string())?;
        pretty(&res)
    }

    #[tool(description = "按 ID 查询单个任务模板的详细信息（含周期规则、计划/截止日期时间等）。")]
    fn get_task(&self, Parameters(p): Parameters<TaskIdParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let conn = state.conn().map_err(|e| e.to_string())?;
        let res = task_service::get_task_by_id(&conn, p.id).map_err(|e| e.to_string())?;
        pretty(&res)
    }

    #[tool(description = "查询历史执行记录（最多返回 1000 条，按计划日期倒序），可按任务、日期范围和状态筛选。")]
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

    #[tool(description = "创建普通待办。只填截止日期不填截止时间时默认按当天 23:59:59 截止；应用锁定状态下会拒绝写入。")]
    fn create_task(&self, Parameters(p): Parameters<CreateTaskParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let input = CreateTaskInput {
            title: p.title,
            description: p.description,
            plan_date: p.plan_date,
            plan_time: p.plan_time,
            due_date: p.due_date,
            due_time: p.due_time,
        };
        let task = task_service::create_task(&state, input).map_err(|e| e.to_string())?;
        self.emit("task:created", json!({ "taskId": task.id }));
        pretty(&task)
    }

    #[tool(description = "修改任务：普通待办可修改标题、描述、计划日期/时间、截止日期/时间；周期任务可修改标题、描述、默认截止时间、结束日期。未提供的字段保持原值。")]
    fn update_task(&self, Parameters(p): Parameters<UpdateTaskParams>) -> Result<String, String> {
        let state = self.app.state::<AppState>();
        let existing = {
            let conn = state.conn().map_err(|e| e.to_string())?;
            task_service::get_task_by_id(&conn, p.id).map_err(|e| e.to_string())?
        };
        let input = if existing.task_type == crate::models::task::TASK_TYPE_NORMAL {
            let due_date = match p.due_date {
                Some(s) if s.trim().is_empty() => None,
                Some(s) => Some(s),
                None => existing.due_date.clone(),
            };
            let mut due_time = match p.due_time {
                Some(s) if s.trim().is_empty() => None,
                Some(s) => Some(s),
                None => existing.due_time.clone(),
            };
            // 清空截止日期时同时清空截止时间，避免"设置了时间但无日期"的校验错误
            if due_date.is_none() {
                due_time = None;
            }
            UpdateTaskInput {
                id: existing.id,
                title: p.title.unwrap_or_else(|| existing.title.clone()),
                description: Some(p.description.unwrap_or_else(|| existing.description.clone())),
                plan_date: Some(p.plan_date.unwrap_or_else(|| existing.start_date.clone())),
                plan_time: Some(p.plan_time.unwrap_or_else(|| existing.plan_time.clone().unwrap_or_default())),
                due_date,
                due_time,
                default_due_time: None,
                end_date: None,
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
        let input = CreateRepeatTaskInput {
            title: p.title,
            description: p.description,
            repeat_type,
            repeat_rule: rule,
            start_date: p.start_date,
            end_date: p.end_date,
            default_due_time: p.default_due_time,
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
}

#[rmcp::tool_handler(
    name = "tasknest",
    instructions = "待办清单（TaskNest）本地 MCP 服务：可读取今日/所有/周期任务、日历与历史记录，并创建、修改、完成、取消、删除任务。日期使用本地日期 YYYY-MM-DD，时间使用 HH:MM。应用处于锁定状态时写操作会被拒绝。"
)]
impl rmcp::ServerHandler for TaskNestMcp {}

mod commands;
mod database;
mod error;
mod mcp;
mod models;
mod services;

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

use commands::background_commands::*;
use commands::reminder_commands::*;
use commands::repeat_commands::*;
use commands::search_commands::*;
use commands::settings_commands::*;
use commands::subtask_commands::*;
use commands::task_commands::*;
use commands::window_commands::*;
use commands::work_item_commands::*;

use crate::error::{AppError, AppResult};

/// 全局共享状态：单应用进程、多窗口共用同一个 SQLite 连接与数据访问逻辑
pub struct AppState {
    pub db: Mutex<Connection>,
    pub db_path: PathBuf,
}

impl AppState {
    /// 获取数据库连接锁（所有 SQL 访问都经过这一把锁串行化）
    pub fn conn(&self) -> AppResult<MutexGuard<'_, Connection>> {
        self.db
            .lock()
            .map_err(|_| AppError::System("数据库连接锁异常".into()))
    }
}

/// 系统托盘菜单（PRD 16）：
/// 打开主窗口 / 显示桌面组件 / 隐藏桌面组件 / 锁定·解锁 / 退出程序
fn setup_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    let open_main = MenuItem::with_id(app, "open_main", "打开主窗口", true, None::<&str>)?;
    let show_widget = MenuItem::with_id(app, "show_widget", "显示桌面组件", true, None::<&str>)?;
    let hide_widget = MenuItem::with_id(app, "hide_widget", "隐藏桌面组件", true, None::<&str>)?;
    let toggle_lock = MenuItem::with_id(app, "toggle_lock", "锁定 / 解锁", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出程序", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;

    let menu = Menu::with_items(
        app,
        &[
            &open_main,
            &show_widget,
            &hide_widget,
            &sep1,
            &toggle_lock,
            &sep2,
            &quit,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("todo-desktop-tray")
        .tooltip("待办清单")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open_main" => {
                let app = app.clone();
                // 托盘事件在主线程派发，创建/显示窗口放到后台线程执行，避免阻塞事件循环
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = open_main_internal(&app) {
                        eprintln!("打开主窗口失败: {e}");
                    }
                });
            }
            "show_widget" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = open_widget_internal(&app) {
                        eprintln!("显示桌面组件失败: {e}");
                    }
                    if let Ok(settings) = load_settings_for_events(&app) {
                        emit_settings_events(&app, &settings);
                    }
                });
            }
            "hide_widget" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = hide_widget_internal(&app) {
                        eprintln!("隐藏桌面组件失败: {e}");
                    }
                    if let Ok(settings) = load_settings_for_events(&app) {
                        emit_settings_events(&app, &settings);
                    }
                });
            }
            "toggle_lock" => {
                if let Err(e) = commands::window_commands::toggle_lock(app) {
                    eprintln!("切换锁定状态失败: {e}");
                }
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = open_main_internal(&app) {
                        eprintln!("打开主窗口失败: {e}");
                    }
                });
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}

/// 读取设置（用于托盘菜单操作后广播事件）
fn load_settings_for_events(app: &tauri::AppHandle) -> AppResult<models::settings::AppSettings> {
    let state = app.state::<AppState>();
    let conn = state.conn()?;
    services::settings_service::load_settings(&conn)
}

pub fn run() {
    let app = tauri::Builder::default()
        // 单实例：必须最先注册。重复启动时由已运行实例唤起主窗口，新进程立即退出
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // 回调在主线程的窗口消息处理中执行，转到异步线程再创建/聚焦窗口，避免阻塞事件处理
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = open_main_internal(&app) {
                    eprintln!("唤起主窗口失败: {e}");
                }
            });
        }))
        .manage(mcp::McpManager::default())
        .manage(services::reminder_service::ReminderQueue::default())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let handle = app.handle().clone();

            // 1. 初始化数据库：数据保存在程序所在目录（即安装目录，安装时由用户选择）的 todo.db 中
            let conn = database::connection::init()?;
            let db_path = database::connection::db_path()?;
            app.manage(AppState {
                db: Mutex::new(conn),
                db_path,
            });

            // 2. 启动时补齐周期任务执行记录（电脑关闭期间漏掉的日期会在这里补上）
            {
                let state = app.state::<AppState>();
                let conn = state.conn()?;
                let today = services::repeat_service::today_local();
                for task in services::task_service::list_active_repeat_tasks(&conn)? {
                    services::repeat_service::generate_for_task(&conn, &task, today)?;
                }
            }

            // 3. 系统托盘
            setup_tray(&handle)?;

            // 4. 创建主窗口（由 Rust 统一创建，保证 WebView2 使用同一组浏览器参数）
            open_main_internal(&handle)?;

            // 5. 若上次退出时桌面组件处于显示状态，则启动后自动恢复悬浮组件
            let should_show_widget = {
                let state = app.state::<AppState>();
                let conn = state.conn()?;
                services::settings_service::load_settings(&conn)?.widget_enabled
            };
            if should_show_widget {
                if let Err(e) = open_widget_internal(&handle) {
                    eprintln!("启动桌面组件失败: {e}");
                }
            }

            // 6. 若上次开启着 MCP 服务，则启动时恢复本地 MCP 服务
            let mcp_state = {
                let state = app.state::<AppState>();
                let conn = state.conn()?;
                let settings = services::settings_service::load_settings(&conn)?;
                if settings.mcp_enabled && settings.mcp_token.trim().is_empty() {
                    let token = services::settings_service::generate_mcp_token();
                    services::settings_service::set_raw(&conn, "mcp_token", &token)?;
                    Some((settings.mcp_port, token))
                } else if settings.mcp_enabled {
                    Some((settings.mcp_port, settings.mcp_token))
                } else {
                    None
                }
            };
            if let Some((port, token)) = mcp_state {
                if let Err(e) = mcp::sync_with_settings(&handle, port, token, true) {
                    // 端口可能被其他程序临时占用：保留用户的 mcp_enabled 设置并在后台重试，
                    // 不再静默关闭 MCP（避免用户偏好被永久改掉）
                    eprintln!("启动 MCP 服务失败，将稍后重试: {e}");
                    mcp::retry_start_in_background(handle.clone());
                }
            }

            services::reminder_service::spawn_scheduler(handle.clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    // 关闭主窗口：不退出程序，而是销毁主窗口的 WebView 释放内存；
                    // 再次打开时重新创建。窗口全部销毁时由 ExitRequested 拦截保持托盘常驻
                    api.prevent_close();
                    let app = window.app_handle().clone();
                    tauri::async_runtime::spawn(async move {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.destroy();
                        }
                        let _ = app.emit("window:close-main", ());
                    });
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            // 待办管理
            create_task,
            update_task,
            delete_task,
            get_task,
            get_tasks,
            get_today_tasks,
            complete_occurrence,
            undo_occurrence,
            cancel_occurrence,
            get_task_history,
            get_calendar_summary,
            get_occurrences_by_date,
            // 手动进行中与重开改期
            start_occurrence,
            pause_occurrence,
            reopen_task,
            list_in_progress_tasks,
            get_task_schedule_logs,
            // 全局搜索
            search_all,
            // 待办子项（一层）
            list_subtasks,
            create_subtask,
            update_subtask,
            delete_subtask,
            // 周期任务
            create_repeat_task,
            update_repeat_rule,
            pause_repeat_task,
            resume_repeat_task,
            generate_occurrences,
            get_repeat_statistics,
            // 问题清单 / 需求清单
            create_work_item,
            update_work_item,
            delete_work_item,
            get_work_item,
            list_work_items,
            get_work_item_task_draft,
            convert_work_item_to_task,
            // 设置与数据管理
            get_app_settings,
            save_app_settings,
            get_data_dir,
            exit_app,
            get_pending_reminders,
            complete_reminder,
            snooze_reminder,
            dismiss_reminder,
            dismiss_all_reminders,
            send_test_reminder,
            // 自定义背景图
            save_background_image,
            get_background_image,
            remove_background_image,
            // MCP 服务
            regenerate_mcp_token,
            // 桌面窗口控制
            open_widget,
            hide_widget,
            open_main_window,
            shake_widget_window,
            start_window_drag,
            set_window_top,
            set_window_size,
            set_window_position,
            set_window_opacity,
            set_locked,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|_app_handle, event| {
        if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
            // code 为 None：所有窗口都已销毁（关闭主窗口 / 隐藏悬浮组件），保持托盘常驻；
            // code 为 Some：来自 app.exit(code)（托盘或设置页"退出程序"），正常退出
            if code.is_none() {
                api.prevent_exit();
            }
        }
    });
}

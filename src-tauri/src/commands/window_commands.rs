use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, WebviewUrl, WebviewWindowBuilder};

use crate::commands::settings_commands::emit_settings_events;
use crate::error::{AppError, AppResult};
use crate::models::settings::AppSettings;
use crate::services::settings_service;
use crate::AppState;

const WIDGET_LABEL: &str = "widget";
const MAIN_LABEL: &str = "main";
const WIDGET_MIN_WIDTH: f64 = 260.0;
const WIDGET_MIN_HEIGHT: f64 = 300.0;
static WIDGET_SHAKING: AtomicBool = AtomicBool::new(false);

/// WebView2 浏览器参数（Windows），在保留 Tauri 默认禁用项的基础上降低内存占用：
/// - renderer-process-limit / process-per-site：两个窗口共用同一个渲染进程
/// - disable-gpu：不启动独立 GPU 进程（本应用是轻量 2D 界面，软件渲染足够）
/// - js-flags：限制 V8 堆上限
/// - disable-background-networking 等：关闭后台网络/更新组件（本应用完全离线）
pub const WEBVIEW_BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --renderer-process-limit=1 --process-per-site --disable-gpu --js-flags=--max-old-space-size=64 --disable-background-networking --disable-component-update --disable-domain-reliability --disable-sync --no-first-run";

pub(crate) fn browser_args() -> String {
    let mut args = WEBVIEW_BROWSER_ARGS.to_string();
    // 调试构建（tauri dev）下开放 WebView2 远程调试端口，便于自动化验证；release 不包含
    #[cfg(debug_assertions)]
    args.push_str(" --remote-debugging-port=9222");
    args
}

fn load_from_app(app: &AppHandle) -> AppResult<AppSettings> {
    let state = app.state::<AppState>();
    let conn = state.conn()?;
    settings_service::load_settings(&conn)
}

// ---------------------------------------------------------------------------
// 悬浮组件窗口（widget）：无边框、透明、可拖动、可缩放、可置顶
// ---------------------------------------------------------------------------

/// 创建（或显示）悬浮组件窗口，并把 widget_enabled 记为 true
pub fn open_widget_internal(app: &AppHandle) -> AppResult<()> {
    open_widget_internal_with_focus(app, true)
}

/// 提醒触发时打开悬浮组件窗口：不抢占当前焦点
pub fn open_widget_internal_for_reminder(app: &AppHandle) -> AppResult<()> {
    open_widget_internal_with_focus(app, false)
}

fn open_widget_internal_with_focus(app: &AppHandle, focus: bool) -> AppResult<()> {
    let settings = {
        let state = app.state::<AppState>();
        let conn = state.conn()?;
        settings_service::set_raw(&conn, "widget_enabled", "true")?;
        settings_service::load_settings(&conn)?
    };

    if let Some(window) = app.get_webview_window(WIDGET_LABEL) {
        let _ = window.unminimize();
        window.show()?;
        window.set_always_on_top(settings.always_on_top)?;
        if focus {
            let _ = window.set_focus();
        }
    } else {
        let mut builder = WebviewWindowBuilder::new(app, WIDGET_LABEL, WebviewUrl::App("index.html".into()))
            .title("待办清单 · 桌面组件")
            .inner_size(settings.window_width, settings.window_height)
            .min_inner_size(WIDGET_MIN_WIDTH, WIDGET_MIN_HEIGHT)
            .decorations(false)
            .transparent(true)
            .always_on_top(settings.always_on_top)
            .skip_taskbar(true)
            .resizable(true)
            .additional_browser_args(&browser_args());
        if !focus {
            builder = builder.focused(false);
        }
        // Windows 透明窗口：使用 WS_EX_NOREDIRECTIONBITMAP 避免白色底与白屏闪烁
        #[cfg(windows)]
        {
            builder = builder.no_redirection_bitmap(true);
        }
        if let (Some(x), Some(y)) = (settings.window_x, settings.window_y) {
            if x.is_finite() && y.is_finite() {
                builder = builder.position(x, y);
            }
        }
        let window = builder.build()?;
        if focus {
            let _ = window.set_focus();
        }
    }
    Ok(())
}

/// 销毁前保存悬浮组件当前的位置与尺寸，下次显示重建时恢复
fn save_widget_geometry(app: &AppHandle, window: &tauri::WebviewWindow) -> AppResult<()> {
    let scale = window.scale_factor().unwrap_or(1.0);
    let size = window
        .inner_size()
        .ok()
        .map(|s| (s.width as f64 / scale, s.height as f64 / scale))
        .filter(|(w, h)| *w >= 200.0 && *h >= 200.0);
    let position = window
        .outer_position()
        .ok()
        .map(|p| (p.x as f64 / scale, p.y as f64 / scale));

    let state = app.state::<AppState>();
    let conn = state.conn()?;
    if let Some((w, h)) = size {
        settings_service::set_raw(&conn, "window_width", &format!("{w:.1}"))?;
        settings_service::set_raw(&conn, "window_height", &format!("{h:.1}"))?;
    }
    if let Some((x, y)) = position {
        settings_service::set_raw(&conn, "window_x", &format!("{x:.1}"))?;
        settings_service::set_raw(&conn, "window_y", &format!("{y:.1}"))?;
    }
    Ok(())
}

/// 隐藏悬浮组件：保存位置尺寸后销毁窗口与其 WebView，释放内存；
/// 再次显示时由 open_widget_internal 重新创建并恢复位置尺寸
pub fn hide_widget_internal(app: &AppHandle) -> AppResult<()> {
    {
        let state = app.state::<AppState>();
        let conn = state.conn()?;
        settings_service::set_raw(&conn, "widget_enabled", "false")?;
    }
    if let Some(window) = app.get_webview_window(WIDGET_LABEL) {
        let _ = save_widget_geometry(app, &window);
        window.destroy()?;
    }
    Ok(())
}

/// 打开完整管理窗口
pub fn open_main_internal(app: &AppHandle) -> AppResult<()> {
    if let Some(window) = app.get_webview_window(MAIN_LABEL) {
        let _ = window.unminimize();
        window.show()?;
        let _ = window.set_focus();
    } else {
        let window = WebviewWindowBuilder::new(app, MAIN_LABEL, WebviewUrl::App("index.html".into()))
            .title("待办清单")
            .inner_size(1080.0, 760.0)
            .min_inner_size(880.0, 600.0)
            .center()
            .additional_browser_args(&browser_args())
            .build()?;
        let _ = window.set_focus();
    }
    let _ = app.emit("window:open-main", ());
    Ok(())
}

#[tauri::command]
pub async fn open_widget(app: AppHandle) -> AppResult<()> {
    open_widget_internal(&app)?;
    if let Ok(settings) = load_from_app(&app) {
        emit_settings_events(&app, &settings);
    }
    Ok(())
}

#[tauri::command]
pub async fn hide_widget(app: AppHandle) -> AppResult<()> {
    hide_widget_internal(&app)?;
    if let Ok(settings) = load_from_app(&app) {
        emit_settings_events(&app, &settings);
    }
    Ok(())
}

#[tauri::command]
pub async fn open_main_window(app: AppHandle) -> AppResult<()> {
    open_main_internal(&app)
}

/// 水平抖动悬浮组件窗口（物理移动窗口，避免 CSS 变换铺满窗口时被界面裁切）
#[tauri::command]
pub async fn shake_widget_window(app: AppHandle) -> AppResult<()> {
    if WIDGET_SHAKING.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let Some(window) = app.get_webview_window(WIDGET_LABEL) else {
        WIDGET_SHAKING.store(false, Ordering::SeqCst);
        return Ok(());
    };
    let Ok(origin) = window.outer_position() else {
        WIDGET_SHAKING.store(false, Ordering::SeqCst);
        return Ok(());
    };
    let scale = window.scale_factor().unwrap_or(1.0);
    tauri::async_runtime::spawn(async move {
        const OFFSETS: [f64; 10] = [-10.0, 10.0, -8.0, 8.0, -6.0, 6.0, -3.0, 3.0, -1.0, 0.0];
        for offset in OFFSETS {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            let dx = (offset * scale).round() as i32;
            let _ = window.set_position(tauri::Position::Physical(
                tauri::PhysicalPosition::new(origin.x + dx, origin.y),
            ));
        }
        let _ = window.set_position(tauri::Position::Physical(origin));
        WIDGET_SHAKING.store(false, Ordering::SeqCst);
    });
    Ok(())
}

/// 开始拖动窗口（默认悬浮组件）。
/// Windows 下绕开 tao 内置的 start_dragging：其 dragging 标志只在 WM_EXITSIZEMOVE 时复位，
/// 若拖动请求（经 IPC 异步到达）在鼠标松开后才被处理，Windows 不会进入移动循环，
/// 该标志会永久保持 true，导致此后所有拖动都静默失效（tao issue #1470）。
/// 这里直接发送 WM_NCLBUTTONDOWN(HTCAPTION)，不依赖该标志，并在鼠标已松开时忽略请求。
#[tauri::command]
pub async fn start_window_drag(app: AppHandle, window_label: Option<String>) -> AppResult<()> {
    let target = window_label.unwrap_or_else(|| WIDGET_LABEL.to_string());
    let Some(window) = app.get_webview_window(&target) else {
        return Ok(());
    };

    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, ReleaseCapture, VK_LBUTTON,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetCursorPos, PostMessageW, HTCAPTION, WM_NCLBUTTONDOWN,
        };

        let hwnd = window.hwnd()?;
        // HWND 指针不是 Send，转成整数再移入主线程闭包
        let hwnd_raw = hwnd.0 as isize;
        app.run_on_main_thread(move || unsafe {
            let hwnd = hwnd_raw as HWND;
            // 左键已松开：忽略迟到的拖动请求
            let pressed = (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0;
            if !pressed {
                return;
            }
            let mut pos = POINT { x: 0, y: 0 };
            if GetCursorPos(&mut pos) == 0 {
                return;
            }
            let lparam = (((pos.y as i16 as u16) as usize) << 16 | ((pos.x as i16 as u16) as usize)) as LPARAM;
            ReleaseCapture();
            PostMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as WPARAM, lparam);
        })?;
    }

    #[cfg(not(windows))]
    {
        window.start_dragging()?;
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// 窗口属性控制
// ---------------------------------------------------------------------------

/// 设置窗口置顶（默认作用于悬浮组件窗口），并持久化 always_on_top 设置
#[tauri::command]
pub async fn set_window_top(
    app: AppHandle,
    state: State<'_, AppState>,
    window_label: Option<String>,
    top: bool,
) -> AppResult<AppSettings> {
    let target = window_label.unwrap_or_else(|| WIDGET_LABEL.to_string());
    let settings = {
        let conn = state.conn()?;
        settings_service::set_raw(&conn, "always_on_top", if top { "true" } else { "false" })?;
        settings_service::load_settings(&conn)?
    };
    if let Some(window) = app.get_webview_window(&target) {
        window.set_always_on_top(top)?;
    }
    emit_settings_events(&app, &settings);
    Ok(settings)
}

/// 设置窗口尺寸并保存悬浮组件尺寸（仅在尺寸确实发生变化时才调整窗口，避免事件回环）
#[tauri::command]
pub async fn set_window_size(
    app: AppHandle,
    state: State<'_, AppState>,
    window_label: String,
    width: f64,
    height: f64,
) -> AppResult<()> {
    if !width.is_finite() || !height.is_finite() || !(200.0..=10000.0).contains(&width) || !(200.0..=10000.0).contains(&height) {
        return Err(AppError::Validation("窗口尺寸超出有效范围".into()));
    }
    if window_label == WIDGET_LABEL {
        let conn = state.conn()?;
        settings_service::set_raw(&conn, "window_width", &format!("{width:.1}"))?;
        settings_service::set_raw(&conn, "window_height", &format!("{height:.1}"))?;
    }
    if let Some(window) = app.get_webview_window(&window_label) {
        let scale = window.scale_factor().unwrap_or(1.0);
        let current = window
            .inner_size()
            .ok()
            .map(|size| (size.width as f64 / scale, size.height as f64 / scale));
        let same = matches!(current, Some((w, h)) if (w - width).abs() < 1.5 && (h - height).abs() < 1.5);
        if !same {
            window.set_size(tauri::Size::Logical(LogicalSize::new(width, height)))?;
        }
    }
    Ok(())
}

/// 设置窗口位置并保存悬浮组件坐标（仅在位置确实发生变化时才移动窗口，避免事件回环）
#[tauri::command]
pub async fn set_window_position(
    app: AppHandle,
    state: State<'_, AppState>,
    window_label: String,
    x: f64,
    y: f64,
) -> AppResult<()> {
    if !x.is_finite() || !y.is_finite() {
        return Err(AppError::Validation("窗口位置无效".into()));
    }
    if window_label == WIDGET_LABEL {
        let conn = state.conn()?;
        settings_service::set_raw(&conn, "window_x", &format!("{x:.1}"))?;
        settings_service::set_raw(&conn, "window_y", &format!("{y:.1}"))?;
    }
    if let Some(window) = app.get_webview_window(&window_label) {
        let scale = window.scale_factor().unwrap_or(1.0);
        let current = window
            .outer_position()
            .ok()
            .map(|pos| (pos.x as f64 / scale, pos.y as f64 / scale));
        let same = matches!(current, Some((cx, cy)) if (cx - x).abs() < 1.5 && (cy - y).abs() < 1.5);
        if !same {
            window.set_position(tauri::Position::Logical(LogicalPosition::new(x, y)))?;
        }
    }
    Ok(())
}

/// 设置透明度（0% ~ 100%）：校验并持久化，前端通过 CSS 变量作用于整个悬浮组件的背景层
#[tauri::command]
pub async fn set_window_opacity(
    app: AppHandle,
    state: State<'_, AppState>,
    opacity: f64,
) -> AppResult<AppSettings> {
    if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
        return Err(AppError::Validation("透明度需在 0% 到 100% 之间".into()));
    }
    let settings = {
        let conn = state.conn()?;
        settings_service::set_raw(&conn, "opacity", &format!("{opacity}"))?;
        settings_service::load_settings(&conn)?
    };
    emit_settings_events(&app, &settings);
    Ok(settings)
}

/// 设置锁定状态：由后端统一管理并同步到两个窗口；锁定后业务命令会拒绝写操作
#[tauri::command]
pub async fn set_locked(
    app: AppHandle,
    state: State<'_, AppState>,
    locked: bool,
) -> AppResult<AppSettings> {
    let settings = {
        let conn = state.conn()?;
        settings_service::set_raw(&conn, "locked", if locked { "true" } else { "false" })?;
        settings_service::load_settings(&conn)?
    };
    emit_settings_events(&app, &settings);
    Ok(settings)
}

/// 托盘菜单「锁定 / 解锁」：切换锁定状态
pub fn toggle_lock(app: &AppHandle) -> AppResult<()> {
    let settings = {
        let state = app.state::<AppState>();
        let conn = state.conn()?;
        let next = !settings_service::is_locked(&conn)?;
        settings_service::set_raw(&conn, "locked", if next { "true" } else { "false" })?;
        settings_service::load_settings(&conn)?
    };
    emit_settings_events(app, &settings);
    Ok(())
}

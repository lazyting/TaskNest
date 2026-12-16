# TaskNest · 待办清单

轻量级、跨平台（Windows / macOS）、本地运行的个人待办与周期任务管理工具（设计文档中的暂定名 TodoDesktop，现中文名为 **待办清单**）。
无服务器、无网络依赖、无账号体系，所有数据保存在本地 SQLite 中。

- **桌面悬浮小组件**：今日日期、完成进度、今日清单、快速完成、快速新增（快速添加的待办默认今日截止，即今日 23:59:59），支持置顶 / 透明度 / 锁定。
- **完整管理窗口**：今日待办 / 所有待办 / 周期任务 / 日历（展示农历日期）/ 历史记录 / 设置与主题；界面日期统一使用「年/月/日」中文格式。
- **普通待办**：新增、编辑、删除、完成、取消完成、取消任务，记录计划日期/时间；截止时间拆分为「截止日期 + 截止时间（可选）」，未选时间时按截止日期当天 23:59:59 计算（输入框默认不显示）。
- **周期任务**：每天 / 每周 / 每月 / 每年重复，每一次执行生成独立记录；新建周期任务必须选择周期规则（不再提供"不重复"），支持每周多选（如周一、三、五、日）、每月最多 5 个日期（如每月 1 号、15 号）、每年最多 5 条日期（每条可选公历或农历，如每年 1 月 1 日、农历正月初一、农历八月十五）；支持暂停、恢复、修改未来规则；漏掉的日期在下次启动或查询时自动补齐。
- **完成时间与延期**：记录实际完成时间，由 Rust 后端统一判断提前 / 按时 / 延期完成、逾期待办并计算时长。
- **主题**：Light / Dark / Mint / Warm 四套预设主题，两个窗口实时同步。
- **透明度**：悬浮组件 0%～100% 可调，0% 时整个框背景完全透明，可直接看到屏幕下层内容（仅保留文字）。
- **锁定**：透明遮罩层，内容清晰可见但禁止编辑，悬浮组件仍可拖动。
- **数据位置**：数据保存在安装目录中，安装时可在安装程序中选择安装目录；不提供固定的默认数据目录，暂不提供备份功能。
- **系统能力**：系统托盘、开机启动开关。

> 设计文档见 [`docs/TodoDesktop-PRD-技术实施方案-V1.0.md`](docs/TodoDesktop-PRD-技术实施方案-V1.0.md)。

## 技术栈

| 层次     | 技术                                   |
| -------- | -------------------------------------- |
| 桌面框架 | Tauri 2                                |
| 后端     | Rust + rusqlite（bundled SQLite）      |
| 前端     | Vue 3 + TypeScript + Vite + Pinia      |
| 样式     | CSS Variables（四套主题）              |
| 数据存储 | 本地 SQLite（`todo.db`，位于安装目录） |
| 系统能力 | 系统托盘、开机启动（tauri-plugin-autostart） |

核心业务逻辑（创建/修改待办、周期规则、补齐记录、完成与取消、延期计算、锁定校验）全部位于 Rust 后端；Vue 只负责界面与交互，不重复实现周期规则。

## 目录结构

```text
.
├── docs/                               设计文档（PRD + 技术实施方案）
├── index.html
├── package.json / pnpm-lock.yaml / vite.config.ts / tsconfig*.json
├── src/
│   ├── main.ts / App.vue               入口；按窗口 label 渲染 Widget 或 Main
│   ├── api/index.ts                    invoke() 统一封装
│   ├── windows/
│   │   ├── WidgetApp.vue               桌面悬浮组件
│   │   └── MainApp.vue                 完整管理窗口（侧边导航 + 视图）
│   ├── components/
│   │   ├── TaskItem.vue / TaskList.vue 任务卡片与列表
│   │   ├── TaskForm.vue                新建/编辑待办与周期任务
│   │   ├── RepeatSelector.vue          周期规则选择器
│   │   ├── RuleEditModal.vue           修改未来重复规则
│   │   ├── RepeatTaskCard.vue          周期任务卡片（含统计）
│   │   ├── ProgressBar.vue             今日进度条
│   │   ├── WindowToolbar.vue           悬浮组件顶部工具栏（拖动区）
│   │   ├── LockOverlay.vue             锁定遮罩与解锁入口
│   │   └── ConfirmDialog.vue / ToastHost.vue / AppIcon.vue
│   ├── views/
│   │   ├── TodayView.vue / AllTasksView.vue / RepeatTasksView.vue
│   │   ├── CalendarView.vue / HistoryView.vue / SettingsView.vue
│   ├── stores/taskStore.ts settingsStore.ts windowStore.ts
│   ├── styles/variables.css light.css dark.css mint.css warm.css
│   ├── types/task.ts settings.ts
│   └── utils/format.ts overdue.ts repeat.ts toast.ts
└── src-tauri/
    ├── Cargo.toml / Cargo.lock / build.rs / tauri.conf.json
    ├── capabilities/default.json       窗口与插件权限
    ├── icons/                          应用图标（由 `pnpm tauri icon` 生成）
    ├── migrations/001_init.sql         初始数据库结构
    └── src/
        ├── main.rs / lib.rs            启动入口、状态、托盘、窗口事件
        ├── error.rs                    统一错误类型
        ├── commands/                   task / repeat / settings / window commands
        ├── services/                   task / repeat / occurrence / overdue / settings service
        ├── database/                   connection.rs / migrations.rs
        └── models/                     task / occurrence / settings
```

## 环境要求

- Node.js LTS（开发时使用 v26 验证，其他 LTS 版本均可）
- pnpm（推荐；仓库包含 `pnpm-lock.yaml`）
- Rust stable
- Tauri 2 系统依赖：Windows 需要 WebView2 与 C 编译器（MSVC 构建工具，或 windows-gnu 工具链 + MinGW-w64）；macOS 需要 Xcode Command Line Tools

```bash
node -v
rustc --version
cargo --version
pnpm -v
```

## 开发与构建

```bash
pnpm install          # 安装前端依赖
pnpm tauri dev        # 开发模式（同时启动 Vite 与 Tauri）
pnpm typecheck        # vue-tsc 类型检查
pnpm build            # 仅构建前端（vue-tsc + vite build）
pnpm tauri build      # 打包安装程序
```

产物位置：`src-tauri/target/release/bundle/`（Windows 生成 `.msi` / `.exe`，macOS 生成 `.dmg`）。
`.github/workflows/release.yml` 提供基于 tauri-action 的 Windows + macOS 自动构建工作流（推送 `v*` 标签或手动触发）。

## 安装与数据位置

- 不提供固定的默认数据目录。数据目录 = **程序所在目录**，即安装时在安装程序中选定的安装目录。
- Windows 安装包（NSIS，`installMode: currentUser`）：文件名为 `tasknest_<版本>_x64-setup.exe`，默认安装目录 `%LOCALAPPDATA%\tasknest`（路径与快捷方式均为纯 ASCII，应用界面内的产品名仍显示「待办清单」）；安装过程中提供安装目录选择项，可修改为任意用户可写目录；安装后 `todo.db` 及全部数据都保存在该目录中。
- 开发模式下程序位于 `src-tauri/target/debug/`，数据文件为 `src-tauri/target/debug/todo.db`。
- 设置页「数据位置」展示当前数据目录的实际路径；开机启动、窗口位置等设置也保存在同一数据库的 `app_settings` 表中。
- 暂不提供数据库备份与恢复功能（已从界面、命令与依赖中移除）。

### 数据表

- `tasks`：任务主表（普通任务与周期任务模板）。在 PRD 建议字段之外补充了 `plan_time`（计划时间）、`due_at`（普通待办截止时间 UTC ISO）、`due_date` / `due_time` / `due_is_default`（截止日期、截止时间与默认截止标记，迁移 `002_due_date_time.sql`）、`last_generated_date`（增量补齐游标）与 `paused_at`（暂停时间）。迁移 `003_repeat_rules_multi.sql` 起，周期规则支持多条日期与农历，旧格式 JSON 会在启动时自动转换。
- `task_occurrences`：执行记录表，唯一索引 `idx_task_occurrence_unique(task_id, plan_date)` 防止重复生成；外键 `ON DELETE CASCADE`。
- `app_settings`：`always_on_top`、`opacity`、`window_width`、`window_height`、`window_x`、`window_y`、`theme`、`locked`、`widget_enabled`、`autostart`。
- `schema_version`：数据库结构版本，用于程序升级时自动迁移（见 `database/migrations.rs`）。

时间约定：`plan_date` 为本地日期 `YYYY-MM-DD`；`due_at`、`completed_at` 以及设置中的时间均为 UTC ISO 8601 字符串（如 `2026-12-16T14:00:00Z`），界面按本地时区展示。

## 核心业务规则（均由 Rust 实现）

### 任务状态与延期

- 状态：`0 TODO`、`1 DONE`、`2 CANCELLED`。延期不是独立状态，而是实时计算：
  `延期时长 = completed_at − due_at`。
- 判断规则（`services/overdue_service.rs`）：
  - 完成时间早于截止 → `early`（提前完成，`delaySeconds < 0`）
  - 等于截止 → `on_time`
  - 晚于截止 → `late`（延期完成）
  - 未完成且当前时间晚于截止 → `overdue`（逾期待办，`delaySeconds` 为已逾期时长）
  - 未设置截止时间 → `no_due`（不判断延期）
- 普通待办的截止时间拆分为"截止日期 + 截止时间（可选）"：
  - 未选择截止日期 → 不判断延期（`due_at = NULL`）；不允许只填截止时间不填日期。
  - 选择截止日期但未选择时间 → 截止时间按截止日期当天 **23:59:59**（本地时区）计算，`due_time` 为空，`dueIsDefault = true`；表单中的截止时间输入框默认保持空白（不显示默认值）。
  - 选择截止日期与时间 → 按该本地日期时间换算为 UTC ISO 8601 保存。
- 悬浮组件「快速添加今日待办」创建的待办：计划日期为今天，截止日期默认也是今天（未选择时间 → 今天 23:59:59）。
- 周期任务的"默认截止时间"（`default_due_time`）按天生效：`due_at = plan_date + HH:MM`。未设置时，按 **当天 23:59:59** 作为默认截止基准，记录上标记 `dueIsDefault = true`，界面显示"默认截止 23:59:59"以明确标识这是默认规则。
- 新建周期任务必须选择周期规则（每天 / 每周 / 每月 / 每年，不提供"不重复"选项）：每周可多选星期（如周一、三、五、日），每月可选 1–31 日（如每月 1 号），每年可选月份与日期（如每年 1 月 1 日）；选择器下方实时显示规则描述。

### 周期规则

规则以 JSON 存于 `tasks.repeat_rule`：

```json
{ "type": "daily" }
{ "type": "weekly", "weekdays": [1, 3, 5] }
{ "type": "monthly", "days": [1, 15] }
{ "type": "yearly", "dates": [
  { "month": 1, "day": 1 },
  { "month": 1, "day": 1, "calendar": "lunar" },
  { "month": 8, "day": 15, "calendar": "lunar" }
] }
```

- `weekly`：`weekdays` 取 1=周一 … 7=周日。
- `monthly`：`days` 为 1..=31 的日期列表，**每月最多 5 条**；指定 29/30/31 日时，当月不存在该日期则按当月最后一天执行。
- `yearly`：`dates` 为每年日期列表，**每年最多 5 条**；每条 `calendar` 取 `solar`（公历，默认）或 `lunar`（农历）：
  - 公历：`month` 1..=12、`day` 按公历月份；2 月 29 日在非闰年按 2 月 28 日执行。
  - 农历：`month` 1..=12（正月…十二月）、`day` 1..=30（初一…三十），基于 `lunar-lite` 做公历↔农历换算；按**非闰月**匹配（闰月不重复执行）；农历三十在小月（29 天）时按当月最后一天执行。
- 旧版 JSON（`monthly.day` 单个值、`yearly.month/day` 单个值）会在程序启动迁移时自动转换为新格式（`database/migrations.rs::normalize_repeat_rules`）。

### 农历与日期显示

- 日历视图每个日期格显示农历（初一显示月名如「十一月」「闰四月」，其余显示日名如「初八」「廿三」）；选中某天的标题显示完整农历（如「2026年12月16日 周三 农历十一月初八」）。日历接口 `get_calendar_summary` 返回整月每一天（含无任务的日期）及 `lunarText` / `lunarFull`。
- 界面中所有日期展示与日期选择框均使用「年/月/日」中文格式（自定义 `DateInput` 组件展示如「2026年12月16日」或占位「年 / 月 / 日」，不再出现 yyyy/mm/dd）；完成时间显示如「2026年12月16日 20:00:00」。

### 执行记录生成与漏期补齐

- 创建周期任务、程序启动、查询今日任务/日历/历史/统计时，按需为启用的周期任务增量补齐至今天（不超过 `end_date`）。无需后台常驻定时服务。
- 通过 `task_id + plan_date` 唯一约束 + `INSERT OR IGNORE` 防重；`last_generated_date` 记录已生成到的日期。
- 每次周期记录相互独立：今天完成不影响明天，某天未完成也不会自动取消后续日期。

### 暂停 / 恢复 / 修改规则

- **暂停**：先补齐今天及之前的记录，再停止生成；期间不生成记录，历史记录保留。
- **恢复**：把补齐游标推进到"昨天"，暂停期间的日期不补生成，从恢复当天开始重新生成。
- **修改重复规则**：不修改 `last_generated_date`，已生成记录保持不变，新规则只作用于未来尚未生成的日期。

### 锁定

- 锁定状态保存在后端 `app_settings.locked` 中并广播到两个窗口；同时后端所有写命令都会返回"应用已锁定"。
- 锁定界面为**透明遮罩层**：内容清晰可见、不做模糊处理，但遮罩拦截全部业务交互（新增/编辑/删除/完成/取消/切换视图/修改设置均不可用），只保留底部「解锁」入口。
- 悬浮组件的顶部工具栏位于遮罩之上：锁定时仍可拖动窗口移动位置，也可以切换置顶、解锁、打开主窗口或隐藏到托盘。
- 锁定仅用于防误触，不属于安全保护。

### 透明度

- 悬浮组件透明度支持 **0%～100%**，通过 CSS 变量（`--window-opacity` / `--window-opacity-pct`）统一作用于整个框的背景、边框、阴影以及卡片/底栏等所有背景层：
  - 0%：整个悬浮框背景完全透明，可直接看到屏幕下层窗口与桌面内容，仅保留文字（文字始终不透明以保证可读）。
  - 100%：完全不透明。
- Windows 上悬浮组件窗口启用 `transparent(true)` + `no_redirection_bitmap(true)`（WS_EX_NOREDIRECTIONBITMAP），确保 WebView2 不绘制白色底。

## Tauri Commands

前端通过 `src/api/index.ts` 调用，命令定义在 `src-tauri/src/commands/`：

| 模块     | 命令 |
| -------- | ---- |
| 待办管理 | `create_task` `update_task` `delete_task` `get_task` `get_tasks` `get_today_tasks` `complete_occurrence` `undo_occurrence` `cancel_occurrence` `get_task_history` `get_calendar_summary` `get_occurrences_by_date` |
| 周期任务 | `create_repeat_task` `update_repeat_rule` `pause_repeat_task` `resume_repeat_task` `generate_occurrences` `get_repeat_statistics` |
| 设置与数据 | `get_app_settings` `save_app_settings` `get_data_dir` `exit_app` |
| 桌面控制 | `open_widget` `hide_widget` `open_main_window` `set_window_top` `set_window_size` `set_window_position` `set_window_opacity` `set_locked` |

> 说明：涉及窗口创建/操作的命令均为 `async` 命令（在线程池执行），避免同步命令阻塞主线程导致 WebView2 停在 `about:blank`。

窗口事件（`app.emit` 广播到两个窗口，前端监听后刷新）：

```text
task:created  task:updated  task:completed  task:deleted
settings:changed  theme:changed  lock:changed
window:open-main  window:close-main
```

## 窗口与托盘

- `main`：完整管理窗口，由 Rust 在启动时创建。点击关闭按钮不退出程序，而是**销毁主窗口的 WebView 释放内存**；再次打开（托盘或悬浮组件的展开按钮）时重新创建。
- `widget`：桌面悬浮组件，运行时创建。无边框、透明、可拖动（顶部标题区域）、可缩放、可置顶、不占任务栏；位置与尺寸在拖动/缩放结束后防抖保存到 `app_settings`。点击隐藏时保存当前位置尺寸并**销毁窗口与 WebView**，再次显示时重新创建并恢复位置尺寸。
- 当所有窗口都被关闭/隐藏后，通过 `RunEvent::ExitRequested` 拦截自动退出，应用继续以系统托盘常驻；只有托盘菜单或设置页的「退出程序」调用 `app.exit(0)` 才会真正退出。
- 系统托盘菜单：打开主窗口 / 显示桌面组件 / 隐藏桌面组件 / 锁定·解锁 / 退出程序；左键单击托盘图标打开主窗口。
- 开机启动开关通过 `tauri-plugin-autostart` 调用系统启动项（Windows 启动项 / macOS 登录启动项）。

## 性能与内存优化

Rust 后端与两个窗口共用一组 WebView2 浏览器参数（`window_commands.rs::WEBVIEW_BROWSER_ARGS`，主窗口与悬浮组件创建时都会传入）：

```text
--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection   (保留 Tauri 默认项)
--renderer-process-limit=1 --process-per-site                    两个窗口共用同一个渲染进程
--disable-gpu                                                    不启动独立 GPU 进程（轻量 2D 界面用软件渲染）
--js-flags=--max-old-space-size=64                               限制 V8 堆上限
--disable-background-networking --disable-component-update
--disable-domain-reliability --disable-sync --no-first-run       关闭后台网络与更新组件（应用完全离线）
```

另外，关闭主窗口 / 隐藏悬浮组件会销毁对应 WebView（见「窗口与托盘」），所有窗口关闭后 WebView2 进程全部退出，仅保留托盘常驻的 Rust 进程。

Windows 实测（release 构建，`pnpm tauri build --no-bundle` 产物 4.6 MB；"工作集"会跨进程重复计算共享的 WebView2 运行时页面，"私有"更接近真实占用）：

| 场景 | 工作集合计 | 私有内存合计 | 进程数 |
| --- | --- | --- | --- |
| 优化前 release（主窗口 + 悬浮组件） | 462.7 MB | 227.1 MB | 8 |
| 仅合并渲染进程 | 397.5 MB | 201.9 MB | 7 |
| **优化后 release（主窗口 + 悬浮组件）** | **353.1 MB** | **110.6 MB** | 7 |
| 优化后仅悬浮组件（关闭主窗口） | 337.8 MB | 110.9 MB | — |
| 优化后全部窗口关闭（仅托盘常驻） | 29.5 MB | 5.9 MB | 1 |

- 空闲 CPU：0s / 5s（无后台轮询）。
- 对比：开发模式（`pnpm tauri dev`，debug 二进制 + Vite 开发服务器）双窗口约 516 MB 工作集 / 281 MB 私有内存，另加约 150 MB 的 node 工具进程；正式使用建议以 release 构建为准。
- 权衡：`--disable-gpu` 使用软件渲染，已验证两个窗口渲染与 0% 透明穿透正常；若个别显卡驱动下遇到显示异常，可从 `WEBVIEW_BROWSER_ARGS` 中移除该参数。
- 权衡：关闭主窗口/隐藏组件后界面状态不保留（重新打开回到默认视图），换取隐藏期间的内存释放。

## 验收测试对照（PRD 19）

| 编号 | 场景 | 实现位置 |
| ---- | ---- | -------- |
| T01–T03 | 普通待办的创建、完成与实际完成时间、延期计算 | `task_service.rs` `overdue_service.rs` |
| T04–T05 | 每日任务每天独立生成、今日完成不影响明天 | `repeat_service.rs` `generate_for_task` + 唯一索引 |
| T06 | 漏开机三天自动补齐 | 启动时与查询时的 `generate_for_task`（按 `last_generated_date` 增量补齐） |
| T07 | 修改重复规则历史不变 | `update_repeat_rule` 不修改已生成记录与游标 |
| T08 | 暂停期间不生成 | `pause_task` / `resume_task` |
| T09 | 每月 31 日短月份 | `rule_matches` → `min(day, days_in_month)` |
| T10 | 每年 2 月 29 日非闰年 | `rule_matches` → `min(day, days_in_month)` |
| T11 | 双窗口数据一致 | 单进程共享 `AppState` 数据库 + `task:*` 事件广播刷新 |
| T12 | 锁定后不能修改 | 透明遮罩 + 后端 `ensure_unlocked` |
| T13 | 切换主题两窗口同步 | `settings:changed` / `theme:changed` 广播 + CSS Variables |
| T14 | 关闭主窗口悬浮组件正常运行 | `CloseRequested` 仅隐藏主窗口 |
| T15 | 重启数据不丢失 | SQLite 文件（安装目录）+ `app_settings` |
| T16 | 备份恢复 | 暂不提供（已从界面、命令与依赖中移除） |

## 当前验证状态

- ✅ `pnpm typecheck`（vue-tsc）与 `pnpm build` 已通过。
- ✅ Rust 后端已在 Windows 上编译，并通过 `pnpm tauri dev` 启动；通过 WebView2 远程调试做了运行期验证：运行中创建悬浮组件窗口、创建/完成/删除任务、双窗口事件同步、锁定拦截与透明遮罩（内容可见、仅遮罩拦截内容区点击、顶部工具栏仍可拖动）、0% 透明度完全透明、主题同步、数据目录获取、已移除备份命令；截止日期/时间拆分（仅日期→当天 23:59:59 且 dueIsDefault、日期+时间、无截止、仅时间被拒绝、编辑更新）、快速添加今日截止、新建周期任务不提供"不重复"及每周多选/每月/每年自定义规则；每月多条（1/15/31 日含短月回退）、每年多条公历+农历（春节/端午/中秋日期与万年历一致、农历三十小月回退）、每月/每年超过 5 条被拒绝、日历整月返回并显示农历、日期输入与展示为「年/月/日」中文格式；release 构建与内存优化（隐藏/关闭即销毁 WebView、全部窗口关闭托盘常驻、退出程序正常退出、双窗口私有内存约 111 MB、仅托盘常驻约 30 MB）。
- 说明：本机验证使用 `stable-x86_64-pc-windows-gnu` 工具链 + MinGW-w64（WinLibs）链接；`Cargo.toml` 中 `crate-type` 为 `["staticlib", "rlib"]`（不含 `cdylib`），MSVC 工具链同样适用。
- 安装程序（含安装目录选择页）需通过 `pnpm tauri build` 在 Windows/macOS 上打包后实测；跨平台窗口透明、置顶、托盘、开机启动等行为需在 Windows 与 macOS 上分别实测。
- macOS 正式分发需要 Apple Developer 签名与公证，Windows 正式发布建议代码签名。

# 待办清单 · TaskNest

轻量级、跨平台、本地运行的个人待办与周期任务管理工具（设计文档中的暂定名为 TodoDesktop，现名 **待办清单** / **tasknest**）。
无服务器、无网络请求、无账号体系，所有数据保存在本地 SQLite 文件 `todo.db` 中。

[下载最新版](https://github.com/lazyting/TaskNest/releases/latest) · [设计文档](docs/TodoDesktop-PRD-技术实施方案-V1.0.md) · [源码仓库](https://github.com/lazyting/TaskNest)

## 下载与安装

- **最新版本**：[v0.3.7](https://github.com/lazyting/TaskNest/releases/tag/v0.3.7)
- **覆盖安装/升级**：已安装旧版本时直接运行新安装包即可，安装器会检测已安装版本并默认沿用原安装目录；升级过程不会删除 `todo.db` 与 `backgrounds/` 数据（建议安装前先从托盘退出程序）。
- **Windows x64 安装包**：[`tasknest_0.3.7_x64-setup.exe`](https://github.com/lazyting/TaskNest/releases/download/v0.3.7/tasknest_0.3.7_x64-setup.exe)（约 2.54 MB）
  SHA-256：`6890615ed616089329a53c338b1918c01224d6ee483138bdced80e2dccc1817d`

安装步骤：

1. 双击 `tasknest_0.3.7_x64-setup.exe`，按向导安装；在安装页面可以**修改安装目录**。
2. 默认安装到 `%LOCALAPPDATA%\tasknest`（路径和快捷方式均为纯 ASCII）；界面内产品名显示为「待办清单」。
3. 安装完成后桌面与开始菜单会生成 `tasknest` 快捷方式，直接运行即可。
4. 系统要求：Windows 10 / 11 x64，以及 WebView2 Runtime（Windows 11 自带；缺失时安装程序会自动下载安装）。
   安装包未做代码签名，首次运行如出现 SmartScreen 提示，选择"仍要运行"即可。

数据与卸载：

- 所有数据保存在**程序所在目录**（即你选择的安装目录）的 `todo.db`，请选择有写入权限的目录（默认目录或任意 D 盘文件夹均可）。
- 卸载程序会移除应用与快捷方式，但**不会删除 `todo.db`**；如需彻底清除数据，手动删除安装目录即可。
- 暂不提供数据库备份/恢复功能。
- macOS 安装包需要在 macOS 环境构建，当前 Release 仅提供 Windows 安装包。

## 功能特性

- **普通待办**：新增、编辑、删除、完成、取消完成、取消任务；**计划日期可选**：不设置时作为「未安排」的无日期待办（不进今日任务 / 日历 / 历史记录，也不会逾期），可随时再安排日期；记录计划时间与实际完成时间。截止时间拆分为「截止日期 + 截止时间（可选）」：设置截止信息前需先选择计划日期；只选日期不选时间时按当天 23:59:59 截止（时间输入框默认留空，不显示默认值）；都不选则不判断延期。开始时间（计划日期 + 可选计划时间）须不早于当前时间：填了计划时间按分钟比较（忽略秒数），只选日期时今天及以后允许；编辑旧任务未改动开始时间则放行。
- **子项（一层）与任务详情抽屉**：普通待办可添加最多 50 个子项（标题 + 勾选），把一件事拆成小步骤。列表卡片不再铺开描述与子项，只保留标题、状态标签与细进度条（`子项 x/y`）；点击任务标题、进度条或已完成 / 已取消卡片上的 `子项 x/y`，从右侧滑出任务详情抽屉（约 420px）：顶部为主任务标题 + 完成勾选 + 状态标签，中部为起止时间 / 提醒 / 开始时间 / 完整描述，下方独立区块展示子项（可勾选、悬停删除、底部输入框回车快速添加）与改期轨迹；`Esc` 或点击遮罩关闭，保留列表筛选与滚动位置，历史记录 / 日历中为只读，应用锁定时自动收起，悬浮组件保持紧凑只显示进度条。全部子项勾选后自动完成任务并记录完成时间，对已完成任务取消勾选任意子项会重新打开任务；新建 / 编辑表单中可增删改子项并保留已有完成状态。周期任务暂不支持子项。
- **标题行布局**：任务卡片、问题 / 想法卡片与周期任务卡片的序号徽标与标题固定在同一行（作为不可拆分的整体），窗口变窄或标题过长时标题在自身区域内断行（第二行与标题起点对齐），状态标签放不下时才单独换到下一行。
- **手动进行中与子项进度**：普通待办卡片操作区可手动「开始 / 暂停」标记进行中（记录开始时间，不会按计划时间或勾选子项自动进入）；进行中的待办标题旁显示「进行中」标签，今日页额外展示未出现在逾期 / 今日列表中的进行中待办；待办有子项时标题下方显示细进度条与 `子项 x/y` 文字。全部勾选子项自动完成任务并清空开始时间，手动完成 / 取消 / 撤销完成 / 重开同样清空并回到普通待办。
- **逾期重开与改期轨迹**：已逾期且处于进行中的普通待办可点「重开 · 另选时间」，选择新的开始日期（+ 可选时间，须不早于当前时间）与可选的新截止日期 / 时间（不早于开始时间，不选则不判断逾期）；确认后清空原截止时间、回到待办状态，并记录一条改期轨迹（调整前后的起止时间，可在重开弹窗与编辑待办的「改期轨迹」中查看）。
- **全局搜索**：主窗口顶栏搜索框（`Ctrl+K` 或 `/` 聚焦，`Esc` 或清空返回原视图）。对普通待办、周期任务、待办子项、问题跟进与想法清单（含关联待办标题）做字面匹配：全角半角与大小写归一、按空白 / 标点切词、多词 AND（每个词都要命中，可落在不同字段）、引号内按短语匹配；标题完全相等 100 / 开头 60 / 包含 40，子项标题 60 / 40 / 25，描述与关联待办标题 15，多词相加；同分按未结束优先、优先级、更新时间排序。结果按相关度平铺，带类别标签、命中高亮与摘要，支持 ↑↓ / Enter / Esc，点击跳转到对应页面并自动清空筛选、滚动定位且短暂高亮。不做同义词、拼音与语义搜索；原「所有待办」「问题 / 想法」页内筛选搜索保留。
- **周期任务**：每天 / 每周 / 每月 / 每年重复，每次执行生成独立记录；新建周期任务必须选择重复规则（不提供"不重复"）。
  - 每周：可多选星期（如周一、三、五、日）
  - 每月：最多 **5 个日期**（如每月 1 号、15 号、31 号）
  - 每年：最多 **5 条日期**，每条可选**公历或农历**（如 1 月 1 日、农历正月初一、农历八月十五）
  - 支持暂停 / 恢复、修改未来规则（不影响历史）；电脑关机期间漏掉的记录在启动或查询时自动补齐
- **问题跟进 / 想法清单**：主窗口侧边栏的「问题跟进」「想法清单」两个模块，用日常语言记录需要跟进解决的问题与想做的事 / 想买的东西，支持新建、编辑、删除、按状态标签页 / 优先级 / 关键词筛选，以及卡片内快速切换状态。
  - 问题跟进状态：待处理 → 处理中 → 已解决 / 已关闭；想法清单状态：考虑中 → 计划做 → 进行中 → 完成了 / 先放着；进入终态自动记录结束时间，重新打开时清空
  - 优先级：低 / 中 / 高 / 紧急（默认「中」），高与紧急在卡片左侧以主题色条提示
  - 目前为**单人模式**：数据归属内置的「个人空间」与本地成员；表结构与服务层已按工作空间 / 成员隔离并预留创建人、负责人字段，后续可平滑扩展团队协作（见下文「问题跟进与想法清单」）
  - **想法转待办**：想法卡片提供「转待办」入口，打开已预填的待办表单（标题、描述沿用想法原值，描述中以 `- `、`* `、`• ` 开头的列表行解析为子项，默认无日期待办），保存后建立关联并在卡片显示「已转待办 #N · 待办中 / 已完成 / 已取消」；一条想法可转多条待办，不改变想法状态（见下文「问题跟进与想法清单」）
- **完成与延期**：记录实际完成时间，由 Rust 后端统一判断提前完成 / 按时完成 / 延期完成 / 逾期待办并计算时长。
- **日历与历史**：月历每个日期格展示农历（初一显示月名如「十一月」，其余显示日名如「初八」）；历史记录支持按任务、状态、日期范围筛选并统计按时/延期/逾期数量。
- **桌面悬浮组件**：今日日期、完成进度、今日清单、快速完成、快速新增（快速添加的待办默认今日 23:59:59 截止）、逾期未完成折叠列表；可拖动、可缩放、可置顶。
- **透明度**：悬浮组件 0%～100% 可调，0% 时整个框背景/边框/阴影完全透明，可直接看到下层窗口内容（仅保留文字）。
- **锁定**：透明遮罩层，内容清晰可见但禁止编辑/删除/完成/切换视图/修改设置，只保留解锁入口；悬浮组件锁定时仍可拖动。
- **主题**：Light / Dark / Mint / Warm 四套主题，两个窗口实时同步；界面日期统一为「年/月/日」中文格式。
- **自定义背景图**：在主题之上叠加自定义背景图（PNG / JPG / WebP / BMP，≤ 8 MB，超大图片前端自动缩放到 2560px 以内）；支持背景图不透明度（0%～100%）、主题色遮罩（0%～90%，保证文字可读）、适应方式（铺满 / 适应）以及是否在悬浮组件显示；带透明通道的 PNG / WebP 在主窗口透出主题底色、在悬浮组件透出桌面，悬浮组件整体透明度 0% 时连背景图一起透明。图片保存在数据目录 `backgrounds/`，不写入数据库。
- **列表序号与序号颜色**：今日待办、所有待办、周期任务、问题跟进、想法清单、日历选中日期、历史记录与悬浮组件中，未完成条目标题前显示序号；从 1 开始、上不封顶，同一页面多个分组整页连续编号（逾期接今日、普通待办接周期任务），已完成 / 已取消 / 终态条目不显示序号、不占用序号且保持原位置。设置页「外观主题」卡片底部提供紧凑的序号颜色面板：可自定义默认颜色（或跟随主题强调色），并按需为任意正整数序号添加单独颜色规则（按序号数字全局生效，未配置的序号使用默认色）；使用原生取色器，不引入第三方组件。
- **提醒**：普通待办与周期任务都可设置提醒，提前量完全自定义。「提前时长」按明确截止时间（周期任务为默认截止时间）提前任意天/小时/分钟；「指定时刻」在截止日期（无截止日期时用计划日期）前 N 天的本地 HH:MM 提醒；上限 365 天，无日期待办不能设提醒。Rust 后台每 20 秒检查一次，包含尚未生成的未来周期记录前瞻；同一拍到点的多条提醒合并为一次。到点后打开桌面组件（不抢占焦点）并让组件窗口左右抖动，组件顶部显示提醒卡片，可完成、稍后提醒（5/10/30 分钟）或忽略，锁定时只禁用完成；错过 24 小时内且仍未完成的补发。Windows 同时发送系统通知（多条合并为一条），macOS / Linux 预留平台适配分支；提醒依赖程序保持运行。设置页「提醒」卡片可开关桌面组件提醒 / 系统通知；MCP 创建与更新任务支持 `reminder` 参数。
- **MCP 服务**：设置页可开启本地 MCP（Streamable HTTP）服务，仅监听 `127.0.0.1` 且必须携带访问令牌，默认关闭；关闭时完全不监听端口。开启后 Claude Desktop / Claude Code 等 MCP 客户端可查询与操作任务（含无日期待办与一层子项）、问题跟进与想法清单（共 30 个工具，含 `convert_work_item_to_task` 转待办并建立关联、`list_in_progress` 查询进行中事项、`start_task` / `pause_task` 手动开始 / 暂停待办，复用现有 Rust service 与 SQLite 数据，变更通过事件实时同步到界面）；应用锁定时拒绝写操作；支持自定义端口与重新生成令牌，自动校验 Host / Origin（仅回环地址、拒绝浏览器 Origin）。服务级 `instructions` 与清单工具描述中写明描述书写约定与转待办默认解析规则。
- **窗口与托盘**：关闭主窗口 / 隐藏悬浮组件即销毁对应 WebView 释放内存，全部关闭后托盘常驻（约 30 MB）；系统托盘菜单、开机启动开关。
- **数据位置**：`todo.db` 保存在程序（安装）目录；设置页「数据位置」展示实际路径。

## 技术栈

| 层次     | 技术                                                         |
| -------- | ------------------------------------------------------------ |
| 桌面框架 | Tauri 2（系统 WebView：Windows WebView2 / macOS WKWebView）  |
| 后端     | Rust 2021 + rusqlite（bundled SQLite）+ chrono + lunar-lite   |
| 前端     | Vue 3 + TypeScript + Vite + Pinia                            |
| 样式     | CSS Variables（四套主题）                                    |
| 数据存储 | SQLite 单文件 `todo.db`（位于安装目录）                       |
| 系统能力 | 系统托盘、开机启动（tauri-plugin-autostart）、无边框透明窗口  |

核心业务逻辑（创建/修改待办、周期规则与农历匹配、补齐执行记录、完成与取消、延期计算、锁定校验）全部位于 Rust 后端；Vue 只负责界面与交互，不重复实现业务规则。

```mermaid
flowchart LR
  subgraph UI["Vue 3 前端（两个窗口）"]
    W["widget 悬浮组件"]
    M["main 管理窗口"]
  end
  W -->|invoke / listen| C["Tauri Commands"]
  M -->|invoke / listen| C
  C --> S["Rust Services<br/>task · repeat · occurrence · overdue · settings · lunar · work_item · workspace"]
  S --> D[("SQLite todo.db")]
```

## 目录结构

```text
.
├── docs/                               设计文档（PRD + 技术实施方案）
├── index.html
├── package.json / pnpm-lock.yaml / pnpm-workspace.yaml / vite.config.ts / tsconfig*.json
├── src/
│   ├── main.ts / App.vue               入口；按窗口 label 渲染 Widget 或 Main
│   ├── api/index.ts                    invoke() 统一封装
│   ├── windows/
│   │   ├── WidgetApp.vue               桌面悬浮组件
│   │   └── MainApp.vue                 完整管理窗口（侧边导航 + 视图）
│   ├── components/
│   │   ├── TaskItem.vue / TaskList.vue 任务卡片与列表（标题行、状态标签、子项进度条入口）
│   │   ├── TaskForm.vue                新建 / 编辑待办与周期任务（含开始时间校验与改期轨迹）
│   │   ├── ReopenDialog.vue            逾期进行中待办重开改期弹窗（新起止时间 + 改期轨迹）
│   │   ├── TaskDetailDrawer.vue        右侧任务详情抽屉（完整描述、子项勾选 / 添加 / 删除、改期轨迹）
│   │   ├── RepeatSelector.vue          周期规则选择器（多条日期、公历/农历）
│   │   ├── RuleEditModal.vue           修改未来重复规则
│   │   ├── RepeatTaskCard.vue          周期任务卡片（含统计）
│   │   ├── WorkItemCard.vue            问题跟进 / 想法卡片（快速切换状态、想法转待办与关联待办徽章）
│   │   ├── WorkItemForm.vue            新建 / 编辑问题或想法
│   │   ├── DateInput.vue               中文「年/月/日」日期输入（可选日期支持清除）
│   │   ├── ProgressBar.vue             今日进度条
│   │   ├── WindowToolbar.vue           悬浮组件顶部工具栏（拖动区）
│   │   ├── LockOverlay.vue             透明锁定遮罩与解锁入口
│   │   ├── AppBackground.vue           自定义背景图层（主窗口与悬浮组件共用）
│   │   └── ConfirmDialog.vue / ToastHost.vue / AppIcon.vue
│   ├── views/
│   │   ├── TodayView.vue / AllTasksView.vue / RepeatTasksView.vue
│   │   ├── WorkItemsView.vue           问题跟进 / 想法清单共用视图（按 kind 区分）
│   │   ├── SearchView.vue              全局搜索结果页（类别标签、高亮、键盘选择）
│   │   └── CalendarView.vue / HistoryView.vue / SettingsView.vue
│   ├── stores/                         taskStore.ts / settingsStore.ts / windowStore.ts
│   ├── styles/                         variables.css / light.css / dark.css / mint.css / warm.css
│   ├── types/                          task.ts / workItem.ts / search.ts / settings.ts
│   └── utils/                          format.ts / overdue.ts / repeat.ts / workItem.ts / schedule.ts / focus.ts / toast.ts / image.ts
└── src-tauri/
    ├── Cargo.toml / Cargo.lock / build.rs / tauri.conf.json
    ├── capabilities/default.json       窗口与插件权限
    ├── icons/                          应用图标
    ├── migrations/
    │   ├── 001_init.sql                初始数据库结构
    │   ├── 002_due_date_time.sql       普通待办截止日期/时间/默认标记
    │   ├── 003_repeat_rules_multi.sql  周期规则多条日期与农历（数据由程序迁移）
    │   ├── 004_work_items.sql          问题跟进 / 想法清单、工作空间与成员（团队预留）
    │   ├── 005_unscheduled_tasks.sql    普通待办计划日期允许为空（无日期待办，重建表保留数据）
    │   ├── 006_task_subtasks.sql        待办一层子项表 task_subtasks
    │   ├── 007_reminders.sql            提醒规则与提醒去重 / 稍后提醒表
    │   ├── 008_task_source_work_item.sql 待办来源清单条目 source_work_item_id（转待办关联）
    │   └── 009_in_progress.sql        手动进行中 started_at 与改期轨迹表 task_schedule_logs
    └── src/
        ├── main.rs / lib.rs            启动入口、状态、托盘、窗口事件与退出拦截
        ├── mcp.rs                      内嵌本地 MCP 服务（rmcp + axum，Streamable HTTP）
        ├── error.rs                    统一错误类型
        ├── commands/                   task / repeat / subtask / work_item / search / settings / window / background commands
        ├── services/                   task / repeat / occurrence / overdue / subtask / work_item / search / workspace / settings / lunar service
        ├── database/                   connection.rs / migrations.rs
        └── models/                     task / occurrence / subtask / work_item / settings
```

## 核心设计（Rust 后端）

### 任务状态与延期

- 状态：`0 TODO`、`1 DONE`、`2 CANCELLED`。延期不是独立状态，而是根据时间实时计算：`延期时长 = completed_at − due_at`。
- 判断规则（`services/overdue_service.rs`）：

  | 情况 | 状态（`overdueState`） |
  | --- | --- |
  | 完成时间早于截止 | `early` 提前完成（`delaySeconds < 0`） |
  | 完成时间等于截止 | `on_time` 按时完成 |
  | 完成时间晚于截止 | `late` 延期完成 |
  | 未完成且当前时间晚于截止 | `overdue` 逾期待办 |
  | 未设置截止时间 | `no_due` 不判断延期 |

- 普通待办截止时间：未选择截止日期 → 不判断延期（不允许只填时间不填日期）；选择日期未选时间 → 按截止日期当天 **23:59:59**（本地时区）计算，`dueIsDefault = true`，表单时间框保持空白；选择日期与时间 → 按本地时间换算为 UTC ISO 8601 保存。
- 周期任务「默认截止时间」（`default_due_time`）按天生效：`due_at = plan_date + HH:MM`；未设置时按当天 **23:59:59** 作为默认截止基准并标记 `dueIsDefault = true`（界面显示"默认截止 23:59:59"）。
- 悬浮组件「快速添加今日待办」：计划日期为今天，截止日期默认也是今天（即今天 23:59:59）。
- 今日任务与逾期判定（`get_today_tasks`）：截止日期包含当天一整天，未完成且当前时间晚于 `due_at` 才算逾期。
  - 今日任务 = 计划日期为今天的记录 + 计划日期早于今天、截止时间在今天及以后（`due_at >= 今日 00:00`）的记录：未完成的持续显示（如 24 号创建、截止日期 25 号的待办，25 号当天仍显示在今日任务中，25 号 23:59:59 结束后才进入逾期，并显示原计划日期）；今天内完成的仍保留显示并计入今日进度。
  - 逾期未完成 = 未完成且已超过截止时间；未设置截止时间的待办在计划日期当天结束后视为逾期。
- 周期任务「结束日期」包含当天：`generate_for_task` 生成记录时 `plan_date <= end_date` 的日期均会生成。

### 无日期待办与一层子项

- **无日期待办（未安排）**：
  - 普通待办的计划日期可选：`tasks.start_date` 与 `task_occurrences.plan_date` 允许为 `NULL`（迁移 005 按 SQLite 推荐流程重建两张表，保留原有数据、主键、索引与外键）；周期任务的开始日期仍必填。
  - 无日期待办不进入今日任务、逾期、日历、历史记录与悬浮组件；仅在「所有待办」中展示，卡片带「未安排」标签，可按「全部日期 / 有日期 / 未安排」筛选（`TaskFilter.undated`）。
  - 无日期时不记录计划时间与截止日期/时间（设置截止信息前必须先设置计划日期）；随时可在编辑表单中安排日期（或点击日期框清除按钮转为未安排），安排后按有日期待办规则流转。
  - 「今日待办」页的新建与悬浮组件快速添加仍默认今天；「所有待办」页点击「新建待办」默认不设置日期（未安排），可手动选择日期。
- **一层子项**（仅普通待办；周期任务暂不支持）：
  - 表 `task_subtasks`（迁移 006）挂在执行记录 `task_occurrences` 上：`title`、`is_done`、`done_at`、`sort_order`。普通待办只有唯一一条执行记录，子项随任务删除级联删除；单个任务最多 50 个子项，标题 ≤ 200 字符。
  - 执行记录 DTO（今日任务、所有待办、历史记录、日历选中日期等）内嵌 `subtasks`（按 `sort_order` 排序）；周期任务记录为空数组。
  - 完成联动（`subtask_service::update_subtask`，后端统一处理）：勾选子项后若全部子项均已完成且父任务为待办 → 自动完成父任务并记录 `completed_at`（广播 `task:completed`）；对已完成任务取消勾选任意子项 → 父任务回到待办并清空完成时间（广播 `task:updated`）；父任务已取消时只更新子项本身；父任务允许在子项未全部完成时手动完成。
  - 编辑任务时通过 `UpdateTaskInput.subtasks` 全量同步：带 `id` 的子项保留完成状态并更新标题 / 顺序，列表中缺失的已有子项删除，`id` 为空的新增；同步本身不触发父任务自动完成。单个子项也可用 `create_subtask` / `update_subtask` / `delete_subtask`（卡片勾选与 MCP 使用）。
  - 展示：今日待办与所有待办的任务卡片展示子项列表并可直接勾选，底部显示 `子项 x/y` 进度；悬浮组件只读显示进度，历史记录中只读展示勾选状态。子项不单独计入今日进度与统计，父任务仍按 1 条计。

### 自定义背景图

- 设置项（`app_settings`）：`background_image`（`backgrounds/` 下的文件名）、`background_opacity`（0~1）、`background_dim`（0~0.9）、`background_fit`（`cover` / `contain`）、`background_widget`（是否在悬浮组件显示）。
- 上传：前端隐藏 `<input type="file">` 读取图片，超大或超分辨率图片经 canvas 等比缩放到 2560px 以内并压缩；以 data URL 交给 `save_background_image`。后端校验 MIME、文件头（PNG/JPG/WebP/BMP）与大小（≤ 8 MB）后写入数据目录 `backgrounds/bg.<ext>`，清理旧的 `bg.*` 并广播 `settings:changed` / `background:changed`；`get_background_image` 返回 data URL，`remove_background_image` 删除文件并清空设置。图片不进入数据库与安装包。
- 显示：`AppBackground.vue` 在主窗口 `.main-shell` 与悬浮组件 `.widget-shell` 内绘制两层（背景图层 + `color-mix(var(--bg) ...)` 主题色遮罩层），壳层 `isolation: isolate`、背景层 `z-index: -1`；主窗口开启背景图时卡片与侧栏 88% 不透明以透出背景；悬浮组件背景图与遮罩的透明度乘以现有 `--window-opacity`，0% 时保持全透明。读取时禁止路径穿越。

### 列表序号与序号颜色

- 编号工具：`src/utils/sequence.ts` 的 `assignSequence` 按当前显示顺序分配从 1 开始的连续序号，不可计数条目返回 `null` 且不占用序号；同一页面跨分组通过 `next` 延续编号（今日待办：逾期 → 今日；所有待办：普通待办 → 周期任务；历史记录跨日期分组延续）。筛选后按当前显示结果重新编号。
- 计数规则：待办执行记录仅 `status = 待办`（已完成 / 已取消不参与）；周期任务按今日执行记录判断（今日已完成 / 已取消不参与，今日无安排仍参与）；问题跟进 / 想法清单以 `isClosedStatus` 判断终态（已解决 / 已关闭 / 完成了 / 先放着不参与）。
- 展示组件：`SeqBadge.vue` 读取 `settingsStore.seqColorFor(seq)`：单独规则 > 默认颜色 > 主题强调色（CSS 变量兜底 `--seq-color` / `--accent`），徽标背景由 `color-mix` 按 14% 生成。
- 存储与校验：`app_settings` 中 `seq_color`（空表示跟随主题，或 `#rrggbb`）与 `seq_colors`（JSON 对象：序号 → `#rrggbb`）；后端仅接受小写化后的 `#RRGGBB` 与正整数序号，损坏或非法条目加载时忽略；设置变化通过 `settings:changed` 同步到主窗口与悬浮组件。设置页仅为已配置的序号生成规则行，序号可填任意正整数（前 `Number.isSafeInteger`、后端 `u64`），因此没有序号上限，也不会为未配置的大序号占用存储。

### 提醒

- 规则：`tasks.reminder` 保存 JSON，与 `RepeatRule` 一样按 `type` 区分。`before_due`（`minutes_before`，0 为截止时）以明确截止时刻为锚，要求填写截止时间（周期任务为默认截止时间）；`at_time`（`days_before` + 本地 `HH:MM`）以截止日期为锚，无截止日期时用计划日期。上限 365 天，无日期待办不能设提醒，校验在 `task_service` 入口完成。
- 调度：`reminder_service` 每 20 秒一轮，先补齐启用中的周期任务到今天，再从三个来源收集候选：已有的待办执行记录、未来尚未生成的周期记录（按规则向前看 `lookahead_days` 天，不提前生成记录行）、`task_reminder_snooze` 稍后提醒；只取 `remind_at` 落在最近 24 小时窗口内且未完成的项，按 `(remind_at, task_id, plan_date)` 排序并按 `(task_id, plan_date, remind_at)` 去重。
- 去重与交付：`claim_candidates` 用 `task_reminder_log` 主键 `(task_id, plan_date, remind_at)` 的 `INSERT OR IGNORE` 抢占，抢到才交付；所有已开启通道都失败时删除日志行，下一拍重试。弹窗通道调用 `open_widget_internal_for_reminder` 打开桌面组件（`widget_enabled=true`，不抢焦点），新窗口由 `ReminderPanel` 挂载时拉取快照并触发 `shake_widget_window` 抖动（约 50ms 一步移动窗口，约 500ms 后复位），已有窗口通过 `reminder:batch` 追加并再抖一次。同批多条合并为一个提醒卡片和一条系统通知（标题「待办清单 · N 条提醒」，正文最多列 3 个任务名）。
- 动作：弹窗「完成」直接置为已完成（提前多天的提醒会按任务模板补建已完成记录，唯一约束保证当天补齐不重复）；「稍后提醒」upsert 到 `task_reminder_snooze`，到点作为候选再次触发；锁定时禁止完成、保留稍后提醒与忽略。系统通知经 `services/notifier` 平台适配层发送，Windows 使用 `tauri-plugin-notification`，macOS / Linux 预留分支返回未接入错误，不影响桌面组件提醒。

### MCP 服务

- 传输与协议：`rmcp 3.x` 的 `StreamableHttpService` + `axum` 本地 HTTP 服务，仅绑定 `127.0.0.1`（默认端口 17321，可改 1024~65535）。`McpManager` 管理运行句柄与取消令牌；开启/修改端口/重新生成令牌时重启服务，关闭时停止；启动时若设置中 `mcp_enabled=true` 自动恢复。若启动时绑定端口失败（如被其他程序临时占用），不会关闭 `mcp_enabled` 设置，而是在后台每 2 秒重试（最多约 2 分钟，期间用户关闭 MCP 即停止）；仅当本次设置保存涉及 `mcp_enabled` / `mcp_port` 时才同步 MCP 服务，修改其他设置不会影响 MCP。
- 鉴权与安全：所有请求需携带 `Authorization: Bearer <mcp_token>`（或 `?token=<mcp_token>`），否则 401；令牌为 32 位随机十六进制串，首次开启自动生成，可在设置页复制或重新生成。rmcp 校验 Host 仅允许回环地址，并强制 Origin 校验（携带浏览器 Origin 的请求返回 403，防 DNS rebinding）。写操作复用各 service 的 `ensure_unlocked`，应用锁定时返回"应用已锁定"错误；不暴露主题、透明度、窗口位置等界面设置。
- 工具（30 个）：查询 `get_today_tasks`、`list_tasks`（`in_progress` 参数可筛选手动进行中）、`get_task`、`get_task_history`、`get_calendar_summary`、`get_occurrences_by_date`、`get_repeat_statistics`、`list_in_progress`（一次返回进行中的待办 + 清单中「处理中 / 进行中」条目）；写入 `create_task`、`update_task`、`delete_task`、`complete_occurrence`、`undo_occurrence`、`cancel_occurrence`、`start_task`、`pause_task`（手动开始 / 暂停普通待办）、`create_repeat_task`、`update_repeat_rule`、`pause_repeat_task`、`resume_repeat_task`。问题跟进 / 想法清单：查询 `list_work_items`、`get_work_item`（均含 `linkedTasks`）；写入 `create_work_item`、`update_work_item`、`delete_work_item`、`convert_work_item_to_task`。待办子项：查询 `list_subtasks`；写入 `create_subtask`、`update_subtask`、`delete_subtask`。写操作后发出与界面命令相同的 `task:*` / `work_item:*` 事件，界面实时刷新。服务级 `instructions` 与工具描述已写明：普通待办开始时间须不早于当前时间；待办进行中只能手动开始（`start_task`），不会按计划时间或子项进度自动进入，查询进行中事项用 `list_in_progress`。
- 描述书写约定与转待办规则（写在服务级 `instructions` 及 `create_work_item` / `update_work_item` / `convert_work_item_to_task` 工具描述中）：清单描述建议每条具体要点单独一行以 `- ` 开头，来源说明（如「合并原 …：」）与备注用普通行；`convert_work_item_to_task(work_item_id, title?, description?, subtasks?, plan_date?, ...)` 中 `title` / `description` 不传沿用条目原值，`subtasks` 不传或传 `null` 时解析描述中以 `- `、`* `、`• ` 开头的行（每行截断到 200 字、最多 50 条，说明行与备注行不算），传入数组（可为空）则完全以传入为准，适合由 agent 把需求改写成可执行步骤后再转待办。

### 问题跟进与想法清单

- 界面已去术语化：`kind = 0` 显示为「问题跟进 / 问题」，`kind = 1` 显示为「想法清单 / 想法」（内部代码与数据库字段仍沿用 issue / requirement 命名，`kind` 数值不变）。两者共用一张表 `work_items` 与一套服务 `services/work_item_service.rs`，前端共用 `WorkItemsView.vue`（按 `kind` 区分文案与状态集）。
- 状态与终态：

  | 清单 | 状态（`status`） | 终态（记录 `closed_at`） |
  | --- | --- | --- |
  | 问题跟进（`kind = 0`） | `0` 待处理、`1` 处理中、`2` 已解决、`3` 已关闭 | `2` 已解决、`3` 已关闭 |
  | 想法清单（`kind = 1`） | `0` 考虑中、`1` 计划做、`2` 进行中、`3` 完成了、`4` 先放着 | `3` 完成了、`4` 先放着 |

  - 进入终态时记录当前时间到 `closed_at`（终态之间切换保留首次时间），重新打开（非终态）时清空。
  - 优先级 `0` 低、`1` 中（默认）、`2` 高、`3` 紧急；标题必填（≤ 200 字符），描述可选（≤ 5000 字符）。
  - 列表排序：未结束的在前；同组内按优先级从高到低，其次按 `updated_at` 倒序。筛选支持 `kind` / `status` / `priority` / `search`（标题与描述模糊匹配）。
  - 写操作（新建 / 修改 / 删除）与待办一致：受 `ensure_unlocked` 锁定校验保护；后端写入后广播 `work_item:created/updated/deleted` 事件（payload 含 `itemId` 与 `kind`），打开的清单视图短防抖后自动刷新。
- **想法转待办（关联待办）**：
  - 入口：想法卡片操作区的「转待办」按钮（界面仅对想法清单 `kind = 1` 展示；后端按 `work_item_id` 实现，问题跟进同样可用）。点击后调用 `get_work_item_task_draft` 获取预填草稿并打开现有 `TaskForm`（标题「转为待办」、默认无日期待办、顶部提示来源），可在表单中修改标题 / 描述 / 子项 / 计划与截止日期 / 提醒后保存，调用 `convert_work_item_to_task`。
  - 默认映射：标题、描述沿用条目原值；待办没有优先级字段，优先级不带入。子项由 `work_item_service::extract_subtask_titles` 从描述解析：行首去除空白后以 `- `、`* `、`• ` 开头的行去掉标记并 trim 作为一条，空内容忽略，说明行（如「合并原 …：」「对应原 12：」）、备注与普通段落不算；单条超过 200 字截断，最多 50 条。没有列表行的描述（如纯文字想法）解析结果为空，由用户手填。前端表单提交时始终显式传入子项数组（可为空），不再触发默认解析。
  - 关联存储：`tasks.source_work_item_id`（迁移 008，可空外键指向 `work_items(id) ON DELETE SET NULL`，索引 `idx_tasks_source_work_item`）。一条条目可转多条待办；`get_work_item` / `list_work_items` 返回 `linkedTasks`（`id`、`title`、`status`、`planDate`，按待办 id 升序），卡片元信息区显示「已转待办 #N · 待办中 / 已完成 / 已取消」（状态取自执行记录，可悬停查看待办标题）。删除待办仅移除关联；删除条目时待办保留、来源自动置空。
  - 不自动改变条目状态（不做完成 / 重开联动）；转换受 `ensure_unlocked` 保护，成功后广播 `task:created` + `work_item:updated`。
- **单人模式与团队扩展预留**：
  - 表 `workspaces`（`kind`：`0` 个人空间、`1` 团队空间预留）与 `workspace_members`（`display_name`、`is_current`）由迁移 004 内置一条种子数据：个人空间 `#1` 与本地成员 `#1`（「我」）。
  - `services/workspace_service.rs::current_context` 是唯一解析当前操作身份（`workspace_id` + `member_id`）的入口；`work_item_service` 的所有查询都带 `workspace_id` 条件，新建时写入 `created_by`、`assignee_id`（单人模式默认均为本地成员）与 `workspace_id`。
  - 后续接入团队协作时：补充空间 / 成员数据，让 `current_context` 解析当前登录或切换的团队空间与成员，并增加成员分配 / 筛选界面即可；`work_items` 表结构与既有查询条件无需改动。界面目前不展示创建人 / 负责人。

### 手动进行中与逾期重开

- 「进行中」不是新的状态值，而是执行记录上的可空字段 `started_at`（迁移 009）：`进行中 = 状态为待办 && started_at 非空`。只能由用户手动开始（卡片 ▶ 按钮 / MCP `start_task`），不会按计划时间或子项勾选自动进入；暂停（⏸ / `pause_task`）清空 `started_at`。完成、取消、全部子项自动完成、撤销完成 / 取消、重开都会清空并在回到待办时不自动恢复进行中。
- 逾期仍按现有规则（`due_at` 过去且未完成）：进行中任务过了截止时间会同时显示「进行中」与逾期标签。今日页「进行中」区块只列出未出现在逾期 / 今日任务列表中的手动进行中待办，避免重复。
- 逾期且进行中的普通待办可重开（`reopen_task`）：重新选择开始日期（+ 可选时间，须不早于当前时间）与可选的新截止日期 / 时间（不早于开始时间）；清空原截止时间并回到待办，同时向 `task_schedule_logs` 写入一条轨迹（调整前后起止日期 / 时间与 `due_at`），可在重开弹窗与编辑弹窗的「改期轨迹」中查看。周期任务是每日打卡，不参与进行中与重开。
- 开始时间校验（`task_service::validate_plan_start`，前端 `TaskForm` 同口径）：普通待办新建、修改开始时间、重开时，填了计划时间按分钟比较（忽略秒数），只选日期时今天及以后允许，未安排不校验；编辑旧任务未改动开始时间则放行。MCP `create_task` / `update_task` / `convert_work_item_to_task` 同样受此校验。
- 全局搜索（`services/search_service.rs`，命令 `search_all`）：搜索文档从 `tasks`（普通 / 周期）、`task_subtasks`、`work_items` 及关联待办标题实时读取，不建索引、不加依赖。文本归一化为字符级 1:1 映射（全角半角、ASCII 大小写，不改变字符数），匹配为字面包含；引号内为短语；高亮区间按 Unicode 码点返回，前端切片渲染避免拼接 HTML；详情见上文「功能特性 · 全局搜索」。

### 周期规则

规则以 JSON 存于 `tasks.repeat_rule`：

```json
{ "type": "daily" }
{ "type": "weekly", "weekdays": [1, 3, 5] }
{ "type": "monthly", "days": [1, 15] }
{
  "type": "yearly",
  "dates": [
    { "month": 1, "day": 1 },
    { "month": 1, "day": 1, "calendar": "lunar" },
    { "month": 8, "day": 15, "calendar": "lunar" }
  ]
}
```

- `weekly`：`weekdays` 取 1=周一 … 7=周日，可多选。
- `monthly`：`days` 为 1..=31 的日期列表，**最多 5 条**；指定 29/30/31 日而当月不存在该日期时，按当月最后一天执行。
- `yearly`：`dates` 为每年日期列表，**最多 5 条**；每条 `calendar` 取 `solar`（公历，默认）或 `lunar`（农历）：
  - 公历：`month` 1..=12、`day` 按公历月份；2 月 29 日在非闰年按 2 月 28 日执行。
  - 农历：`month` 1..=12（正月…十二月）、`day` 1..=30（初一…三十），基于 `lunar-lite` 做公历↔农历换算；按**非闰月**匹配（闰月不重复执行）；农历三十在小月（29 天）时按当月最后一天执行。
- 旧版 JSON（`monthly.day`、`yearly.month/day` 单值）在程序启动迁移时由 `normalize_repeat_rules` 自动转换为新格式。

### 执行记录生成与漏期补齐

- 创建周期任务、启动程序、查询今日任务 / 日历 / 历史 / 统计时，按需为启用的周期任务增量补齐至今天（不超过 `end_date`）；不依赖后台常驻定时服务。
- 通过 `task_id + plan_date` 唯一约束 + `INSERT OR IGNORE` 防重；`last_generated_date` 记录已生成到的日期。
- 每条周期记录相互独立：今天完成不影响明天，某天未完成也不会自动取消后续日期。
- **暂停**：先补齐今天及之前的记录再停止生成，历史保留；**恢复**：游标推进到"昨天"，暂停期间的日期不补生成，从恢复当天继续；**修改重复规则**：已生成记录保持不变，新规则只作用于未来日期。

### 农历与日期显示

- 日历视图每个日期格显示农历（初一显示月名如「十一月」「闰四月」，其余显示日名如「初八」「廿三」）；选中某天的标题显示完整农历（如「2026年12月16日 周三 农历十一月初八」）。`get_calendar_summary` 返回整月每一天（含无任务日期）及 `lunarText` / `lunarFull`。
- 界面所有日期展示与日期选择框均使用「年/月/日」中文格式（自定义 `DateInput` 组件，如「2026年12月16日」/ 占位「年 / 月 / 日」）；完成时间如「2026年12月16日 20:00:00」。

### 锁定与透明度

- **锁定**：状态保存在 `app_settings.locked` 并广播到两个窗口，后端所有写命令通过 `ensure_unlocked` 拒绝操作。界面为透明遮罩（不模糊、内容清晰可见），拦截内容区业务交互，仅保留底部「解锁」入口；悬浮组件顶部工具栏位于遮罩之上，锁定时仍可拖动窗口、切换置顶、解锁、打开主窗口或隐藏。锁定仅用于防误触，不属于安全保护。
- **透明度**：悬浮组件支持 0%～100%，通过 CSS 变量（`--window-opacity` / `--window-opacity-pct`）统一作用于整个框的背景、边框、阴影和卡片/底栏；0% 时背景层完全透明、仅保留文字，可看到屏幕下层内容。Windows 下悬浮组件窗口启用 `transparent(true)` + `no_redirection_bitmap(true)`（WS_EX_NOREDIRECTIONBITMAP），避免 WebView2 白色底。

### 窗口与托盘

- `main`：完整管理窗口，由 Rust 创建。点击关闭按钮不退出程序，而是销毁主窗口 WebView 释放内存；再次打开（托盘或悬浮组件展开按钮）时重新创建。
- `widget`：桌面悬浮组件，运行时创建。无边框、透明、可拖动（顶部工具栏除按钮外均可拖动）、可缩放、可置顶、不占任务栏；拖动/缩放结束后防抖保存位置尺寸；点击隐藏时保存位置尺寸并销毁窗口与 WebView，再次显示时重建恢复。拖动由后端 `start_window_drag` 命令直接发送 Windows 系统标题栏拖动消息（不经过 Tauri/tao 的 `start_dragging`，避免其 dragging 状态在鼠标先松开时永久卡死导致无法拖动）。
- 单实例：通过 `tauri-plugin-single-instance` 保证只有一个进程；重复启动（如再次双击快捷方式）时新进程立即退出，由已运行实例唤起主窗口（主窗口已关闭则重新创建）。
- 所有窗口关闭/隐藏后，通过 `RunEvent::ExitRequested` 拦截自动退出，应用继续以系统托盘常驻；只有托盘菜单或设置页的「退出程序」调用 `app.exit(0)` 才真正退出。
- 托盘菜单：打开主窗口 / 显示桌面组件 / 隐藏桌面组件 / 锁定·解锁 / 退出程序；左键单击托盘图标打开主窗口。
- 开机启动通过 `tauri-plugin-autostart` 调用系统启动项（Windows 启动项 / macOS 登录启动项）。

## 性能与内存

主窗口与悬浮组件统一由 Rust 创建并传入同一组 WebView2 参数（`window_commands.rs::WEBVIEW_BROWSER_ARGS`）：

```text
--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection   保留 Tauri 默认项
--renderer-process-limit=1 --process-per-site                     两个窗口共用同一个渲染进程
--disable-gpu                                                     不启动独立 GPU 进程（轻量 2D 界面用软件渲染）
--js-flags=--max-old-space-size=64                                限制 V8 堆上限
--disable-background-networking --disable-component-update
--disable-domain-reliability --disable-sync --no-first-run        关闭后台网络与更新组件（应用完全离线）
```

Windows 实测（release 构建 4.6 MB；工作集会跨进程重复计算共享的 WebView2 运行时页面，**私有内存**更接近真实占用）：

| 场景 | 工作集合计 | 私有内存合计 | 进程数 |
| --- | --- | --- | --- |
| 优化前 release（主窗口 + 悬浮组件） | 462.7 MB | 227.1 MB | 8 |
| 仅合并渲染进程 | 397.5 MB | 201.9 MB | 7 |
| **优化后 release（主窗口 + 悬浮组件）** | **353.1 MB** | **110.6 MB** | 7 |
| 优化后仅主窗口（安装版实测） | 325.2 MB | 99.0 MB | — |
| 优化后仅悬浮组件（关闭主窗口） | 337.8 MB | 110.9 MB | — |
| 优化后全部窗口关闭（仅托盘常驻） | 29.5 MB | 5.9 MB | 1 |

- 空闲 CPU：0s / 5s（无后台轮询）。
- 开发模式（`pnpm tauri dev`：debug 二进制 + Vite 开发服务器）双窗口约 395 MB 工作集 / 134 MB 私有内存，另有约 150 MB 的 node 工具进程；正式使用请以 release / 安装版为准。
- 权衡：`--disable-gpu` 为软件渲染，已验证两个窗口渲染、拖动与 0% 透明穿透正常；若个别显卡驱动下显示异常，可从 `WEBVIEW_BROWSER_ARGS` 中移除该参数。关闭主窗口/隐藏组件后界面状态不保留（重新打开回到默认视图）。

## 开发指南

### 环境要求

- Node.js LTS + pnpm（仓库包含 `pnpm-lock.yaml`）
- Rust stable
- Windows：WebView2 与 C 编译器（MSVC 构建工具，或 windows-gnu 工具链 + MinGW-w64）；macOS：Xcode Command Line Tools

### 常用命令

```bash
pnpm install          # 安装前端依赖
pnpm tauri dev        # 开发模式（同时启动 Vite 与 Tauri）
pnpm typecheck        # vue-tsc 类型检查
pnpm build            # 仅构建前端（vue-tsc + vite build）
pnpm tauri build      # 打包全部安装程序
pnpm tauri build --bundles nsis                          # 仅打 Windows NSIS 安装包
pnpm tauri build --no-bundle                             # 仅编译 release 可执行文件
```

打包产物位置：`src-tauri/target/release/bundle/`（NSIS 安装包在 `bundle/nsis/tasknest_<版本>_x64-setup.exe`）。
安装包文件名与默认安装目录（`%LOCALAPPDATA%\tasknest`）由 `tauri.conf.json` 的 `productName: "tasknest"` 决定；应用界面内品牌名「待办清单」为代码内文案，主程序名为 `tododesktop.exe`（`mainBinaryName`）。

> 如果打包时下载 Tauri 工具（NSIS 等）很慢或超时，可设置镜像环境变量后再执行打包：
> `TAURI_BUNDLER_TOOLS_GITHUB_MIRROR_TEMPLATE='https://ghfast.top/https://github.com/<owner>/<repo>/releases/download/<version>/<asset>'`

### 数据库与迁移

数据文件为程序所在目录的 `todo.db`：安装版在安装目录；开发模式下在 `src-tauri/target/debug/todo.db`。

| 表 | 说明 |
| --- | --- |
| `tasks` | 任务主表（普通任务与周期任务模板）。PRD 建议字段外补充：`plan_time`、`due_at`（截止时间 UTC ISO）、`due_date` / `due_time` / `due_is_default`（迁移 002）、`last_generated_date`（补齐游标）、`paused_at`；`start_date` 可为 `NULL`（普通无日期待办，迁移 005）；`source_work_item_id`（来源清单条目，迁移 008，`ON DELETE SET NULL`） |
| `task_occurrences` | 执行记录表；唯一索引 `idx_task_occurrence_unique(task_id, plan_date)`（`plan_date` 可为 `NULL` 表示未安排，迁移 005）；`started_at` 为手动开始（进行中）时间（迁移 009，可空）；外键 `ON DELETE CASCADE` |
| `task_schedule_logs` | 重开改期轨迹（`task_id`、调整前后的 `old/new_start_date`、`plan_time`、`due_date`、`due_time`、`due_at`、`created_at`，迁移 009）；外键指向 `tasks(id) ON DELETE CASCADE` |
| `task_subtasks` | 待办一层子项（`occurrence_id`、`title`、`is_done`、`done_at`、`sort_order`，迁移 006）；外键指向 `task_occurrences(id) ON DELETE CASCADE` |
| `app_settings` | `always_on_top` `opacity` `window_width` `window_height` `window_x` `window_y` `theme` `locked` `widget_enabled` `autostart` |
| `work_items` | 问题跟进与想法清单条目（`kind`、标题、描述、状态、优先级、`created_by`、`assignee_id`、`closed_at` 等，迁移 004）；按 `workspace_id` 隔离 |
| `workspaces` | 工作空间：`kind` 0 个人空间 / 1 团队空间（预留）；迁移 004 内置「个人空间」`#1` |
| `workspace_members` | 空间成员（`display_name`、`is_current`）；迁移 004 内置本地成员「我」`#1`（单人模式当前身份） |
| `schema_version` | 数据库结构版本，启动时自动执行迁移（见 `database/migrations.rs`） |

时间约定：`plan_date` / `due_date` 为本地日期 `YYYY-MM-DD`；`due_at`、`completed_at` 等时间均为 UTC ISO 8601 字符串（如 `2026-12-16T14:00:00Z`），界面按本地时区展示。

### Tauri Commands 与事件

前端通过 `src/api/index.ts` 调用，命令定义在 `src-tauri/src/commands/`：

| 模块 | 命令 |
| --- | --- |
| 待办管理 | `create_task` `update_task` `delete_task` `get_task` `get_tasks` `get_today_tasks` `complete_occurrence` `undo_occurrence` `cancel_occurrence` `get_task_history` `get_calendar_summary` `get_occurrences_by_date` |
| 进行中与重开改期 | `start_occurrence` `pause_occurrence` `reopen_task` `list_in_progress_tasks` `get_task_schedule_logs` |
| 全局搜索 | `search_all` |
| 周期任务 | `create_repeat_task` `update_repeat_rule` `pause_repeat_task` `resume_repeat_task` `generate_occurrences` `get_repeat_statistics` |
| 待办子项 | `list_subtasks` `create_subtask` `update_subtask` `delete_subtask`（子项勾选联动父任务完成 / 重新打开） |
| 问题跟进 / 想法清单 | `create_work_item` `update_work_item` `delete_work_item` `get_work_item` `list_work_items` `get_work_item_task_draft` `convert_work_item_to_task` |
| 设置与数据 | `get_app_settings` `save_app_settings` `get_data_dir` `exit_app` |
| 桌面控制 | `open_widget` `hide_widget` `open_main_window` `set_window_top` `set_window_size` `set_window_position` `set_window_opacity` `set_locked` |

> 涉及窗口创建/操作的命令均为 `async`（在线程池执行），避免同步命令阻塞主线程导致 WebView2 停在 `about:blank`。

窗口事件（`app.emit` 广播到两个窗口，前端监听后刷新）：

```text
task:created  task:updated  task:completed  task:deleted   （子项增删改 / 勾选同样复用 task:updated / task:completed）
work_item:created  work_item:updated  work_item:deleted
settings:changed  theme:changed  lock:changed
window:open-main  window:close-main
```

### 验收测试对照（PRD 19）

| 编号 | 场景 | 实现位置 |
| ---- | ---- | -------- |
| T01–T03 | 普通待办创建、完成与实际完成时间、延期计算 | `task_service.rs` `overdue_service.rs` |
| T04–T05 | 每日任务每天独立生成、今天完成不影响明天 | `repeat_service.rs::generate_for_task` + 唯一索引 |
| T06 | 漏开机三天自动补齐 | 启动/查询时按 `last_generated_date` 增量补齐 |
| T07 | 修改重复规则历史不变 | `update_repeat_rule` 不改已生成记录与游标 |
| T08 | 暂停期间不生成 | `pause_task` / `resume_task` |
| T09 | 每月 31 日短月份 | `rule_matches` → `min(day, days_in_month)` |
| T10 | 每年 2 月 29 日非闰年 | `rule_matches` → `min(day, days_in_month)` |
| T11 | 双窗口数据一致 | 共享 `AppState` 数据库 + `task:*` 事件广播刷新 |
| T12 | 锁定后不能修改 | 透明遮罩 + 后端 `ensure_unlocked` |
| T13 | 切换主题两窗口同步 | `settings:changed` / `theme:changed` + CSS Variables |
| T14 | 关闭主窗口后悬浮组件/托盘继续运行 | `CloseRequested` 阻止关闭并销毁主窗口 WebView；托盘可重新打开 |
| T15 | 重启数据不丢失 | SQLite 文件（安装目录）+ `app_settings` |
| T16 | 备份恢复 | 暂不提供（相关界面、命令与依赖已移除） |

### 验证状态与已知限制

- ✅ 前端：`pnpm typecheck`（vue-tsc）与 `pnpm build` 通过；界面交互经 WebView2 远程调试自动化验证（任务 CRUD、双窗口同步、锁定遮罩、0% 透明、主题同步、周期规则多条/农历、日历农历、中文日期输入等）。
- ✅ 后端：完整功能与边界经运行期 API 验证（截止日期/时间拆分与默认 23:59:59、快速添加今日截止、每月多条短月回退、每年农历春节/端午/中秋与万年历一致、农历三十小月回退、超过 5 条被拒绝等）；MCP 服务经实际启动应用 + HTTP 联调验证（initialize、tools/list（v0.2.0 时为 17 个工具）、创建/完成/取消/修改/删除、周期任务创建/统计/暂停恢复、无令牌与错误令牌 401、跨域 Origin 403）；背景图解码/存储单元测试通过，上传/预览/滑杆/适应方式/悬浮组件显示/移除经 WebView2 自动化验证。
- ✅ 问题跟进 / 想法清单（去术语化）：`cargo test --lib`（含 9 个清单单元测试：迁移种子、创建默认值与归属字段、类型隔离、终态 `closed_at`、状态/优先级/标题校验、排序筛选、部分更新与删除、锁定拒绝写入）通过；界面经 WebView2 远程调试自动化验证（导航更名、状态标签「考虑中 / 计划做 / 进行中 / 完成了 / 先放着」、新建想法、快速切换状态与结束时间、删除等）。
- ✅ 待办无日期与一层子项：`cargo test --lib` 共 24 个测试通过（新增迁移 005/006 结构检查与 v4 旧库升级保留数据 / 外键检查、3 个无日期待办测试、8 个子项测试：创建内嵌 DTO、全部勾选自动完成、取消勾选重新打开、手动完成与已取消父任务规则、编辑同步保留完成状态、单子项增删改、校验与周期任务限制、级联删除、锁定拒绝写入）；`pnpm typecheck` 与 `pnpm build` 通过；界面经 WebView2 远程调试自动化验证（所有待办新建未安排待办与子项、日期筛选、勾选联动自动完成 / 重新打开、无日期完成记录不进入历史、编辑子项改名 / 删除 / 新增并保留完成状态、安排日期后进入今日待办、悬浮组件显示子项进度、历史记录只读展示、日期清除按钮、删除清理）。新增的 9 个 MCP 工具（问题/想法 5 个 + 子项 4 个，共 26 个）尚未做 HTTP 联调验证。
- ✅ v0.3.1 修复验证：对 release 构建做实机输入模拟——连续快速点击悬浮组件标题栏后再拖动，窗口准确移动且可重复拖动，位置正确持久化；重复启动安装包时新进程退出码 0，已运行实例的主窗口被唤起并置于前台（主窗口已关闭时可重新创建）。`pnpm typecheck`、`cargo check` 通过。
- ✅ v0.3.2 修复验证：在测试副本中模拟 MCP 启动时端口被占用——启动 6 秒后 `mcp_enabled` 仍保持 `true`（不再被静默改写）；释放端口后约 5 秒后台重试成功监听，`initialize` 返回 HTTP 200；`cargo test --lib` 24 个测试通过。
- ✅ v0.3.3 列表序号与序号颜色：`pnpm typecheck`、`pnpm build` 通过；`cargo test --lib` 27 个测试通过（新增 3 个序号颜色加载/校验/反序列化测试）；实机编译运行验证：今日待办未完成项显示 1～4 徽标、历史记录跨日期分组连续编号且已完成项无序号、设置页序号颜色面板保持「外观主题」卡片底部一行紧凑布局，点击添加序号规则后正确保存为 `seq_colors={"1":"#3b82f6"}`。
- ✅ v0.3.4 提醒功能：`cargo test --lib` 38 个测试通过（新增提醒规则校验/解析/前瞻、已有记录 / 未来周期记录 / 稍后提醒三来源收集、抢占幂等与释放、提前完成补建记录、锁定规则、队列与 MCP 参数解析）；`pnpm typecheck`、`pnpm build` 通过；开发版实机由用户验证桌面组件提醒卡片、抖动弹窗、合并提醒与系统通知；release 安装包静默升级安装成功（版本信息 0.3.4，原有 `todo.db` 与 `backgrounds/` 保留）。
- ✅ 想法转待办与弹框交互（v0.3.5）：`cargo test --lib` 41 个测试通过（新增迁移 008 结构检查、`extract_subtask_titles` 解析规则测试（`- ` / `* ` / `• `、说明行与备注忽略、截断 200 字、最多 50 条）、转待办默认值与显式覆盖、多条关联与关联待办状态汇总、删除条目 / 删除待办清理关联、锁定拒绝写入）；`pnpm typecheck` 与 `pnpm build` 通过；表单类弹框（待办 / 想法 / 周期规则）点击遮罩不再关闭、保存中 Esc 与关闭按钮不生效，确认弹框保留点遮罩 / Esc 取消并在忙碌时禁止关闭。已构建 `tasknest_0.3.5_x64-setup.exe`（2.50 MiB）并静默覆盖安装到本机（升级前备份 `todo.db`）：启动后 `schema_version` 自动迁移到 8、原有 13 条清单与 11 条待办保留；MCP 服务 version 0.3.5，`tools/list` 返回 27 个工具含 `convert_work_item_to_task`，`instructions` 含描述书写约定，`list_work_items` 返回 `linkedTasks`。界面尚未做 WebView2 自动化验证。
- ✅ 手动进行中、重开改期与全局搜索（v0.3.6）：`cargo test --lib` 48 个测试通过（新增迁移 009 结构检查、开始时间校验新建 / 编辑放行、手动开始 / 暂停与完成取消清空开始时间、全部子项自动完成清空开始时间、逾期重开改期与轨迹记录、搜索解析与归一化、多词 AND 与字段排序及高亮、子项与清单关联待办命中及终态排序）；`pnpm typecheck` 与 `pnpm build` 通过；已构建 `tasknest_0.3.6_x64-setup.exe`（2.54 MiB）。界面尚未做 WebView2 自动化验证；MCP 新增 3 个工具（共 30 个）尚未做 HTTP 联调验证。
- ✅ 任务详情抽屉与标题行布局（v0.3.7）：`pnpm typecheck` 与 `pnpm build` 通过；新增右侧任务详情抽屉（完整描述、子项勾选 / 添加 / 删除、改期轨迹），列表卡片移除描述与内联子项，标题变为打开抽屉的通用入口；修复窄宽度下序号与标题分两行的问题（待办、问题 / 想法、周期任务卡片统一处理）。已构建 `tasknest_0.3.7_x64-setup.exe`（2.54 MiB）；界面尚未做 WebView2 自动化验证。
- ✅ 构建与安装：release 构建通过（v0.3.7 NSIS 安装包 2.54 MB，`tododesktop.exe` 6.77 MB；v0.3.6 安装包 2.54 MB；v0.3.5 安装包 2.50 MB；v0.3.4 安装包 2.49 MB，MSI 3.42 MiB）；v0.3.4 ~ v0.3.7 安装包均已发布到 GitHub Release。
- 说明：Windows 验证使用 `stable-x86_64-pc-windows-gnu` + MinGW-w64 链接；`Cargo.toml` 中 `crate-type = ["staticlib", "rlib"]`（不含 `cdylib`，避免 GNU ld 导出序号超限），MSVC 工具链同样适用。
- 尚未验证：macOS 上的构建与行为（透明窗口、托盘、开机启动等，macOS 正式分发需 Apple Developer 签名与公证）；Windows 正式发布建议代码签名；开机启动开关未做自动化测试；macOS / Linux 的系统通知仅预留平台分支，未实机接入。
- `.github/workflows/release.yml` 提供 tauri-action 的 Windows + macOS 自动构建工作流（推送 `v*` 标签或手动触发，会创建草稿 Release）；当前 v0.3.7 的 Windows 安装包为本地打包后上传。

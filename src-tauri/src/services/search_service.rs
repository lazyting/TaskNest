use std::collections::HashMap;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::models::work_item::{
    ISSUE_STATUS_CLOSED, ISSUE_STATUS_RESOLVED, REQUIREMENT_STATUS_DONE, REQUIREMENT_STATUS_SHELVED,
    WORK_ITEM_KIND_ISSUE, WORK_ITEM_KIND_REQUIREMENT,
};
use crate::services::workspace_service;
use crate::AppState;

/// 搜索结果返回上限
const MAX_RESULTS: usize = 50;
/// 摘要窗口长度（字符数）与命中词前保留的上下文字符数
const SNIPPET_WINDOW: usize = 60;
const SNIPPET_BEFORE: usize = 14;

/// 高亮区间：按 Unicode 字符（码点）下标，左闭右开，与原文一一对应
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HighlightRange {
    pub start: usize,
    pub end: usize,
}

/// 全局搜索结果条目
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResultItem {
    /// 类别：task 普通待办 / repeat 周期任务 / subtask 子项 / issue 问题跟进 / idea 想法清单
    pub category: String,
    /// 条目 ID（待办 / 周期任务 / 清单为自身 ID，子项为子项 ID）
    pub id: i64,
    /// 子项所属待办的任务 ID（仅子项）
    pub task_id: Option<i64>,
    pub title: String,
    pub title_highlights: Vec<HighlightRange>,
    /// 命中摘要（来自描述 / 关联待办标题；子项为空）
    pub snippet: String,
    pub snippet_highlights: Vec<HighlightRange>,
    /// 得分：每个词取各字段最高分，多词相加
    pub score: f64,
    /// 状态值：待办 / 周期任务为执行记录状态（周期任务 0 启用、2 已暂停）；清单为自身状态
    pub status: i64,
    /// 是否已结束 / 已关闭 / 已取消 / 已暂停（同分时未结束的排前）
    pub closed: bool,
    pub priority: i64,
    pub updated_at: String,
    /// 子项所属待办的标题（仅子项，便于结果里提示上下文）
    pub context: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DocCategory {
    Task,
    Repeat,
    Subtask,
    Issue,
    Idea,
}

impl DocCategory {
    fn as_str(self) -> &'static str {
        match self {
            DocCategory::Task => "task",
            DocCategory::Repeat => "repeat",
            DocCategory::Subtask => "subtask",
            DocCategory::Issue => "issue",
            DocCategory::Idea => "idea",
        }
    }
}

struct SearchDoc {
    category: DocCategory,
    id: i64,
    task_id: Option<i64>,
    title: String,
    description: String,
    /// 关联待办标题拼接（仅清单条目）
    linked: Option<String>,
    /// 所属待办标题（仅子项）
    context: Option<String>,
    status: i64,
    closed: bool,
    priority: i64,
    updated_at: String,
    norm_title: String,
    norm_description: String,
    norm_linked: Option<String>,
}

impl SearchDoc {
    #[allow(clippy::too_many_arguments)]
    fn new(
        category: DocCategory,
        id: i64,
        task_id: Option<i64>,
        title: String,
        description: String,
        linked: Option<String>,
        context: Option<String>,
        status: i64,
        closed: bool,
        priority: i64,
        updated_at: String,
    ) -> Self {
        let norm_title = normalize_text(&title);
        let norm_description = normalize_text(&description);
        let norm_linked = linked.as_deref().map(normalize_text);
        Self {
            category,
            id,
            task_id,
            title,
            description,
            linked,
            context,
            status,
            closed,
            priority,
            updated_at,
            norm_title,
            norm_description,
            norm_linked,
        }
    }
}

// ---------------------------------------------------------------------------
// 归一化与查询解析
// ---------------------------------------------------------------------------

/// 字符级 1:1 归一化（不改变字符个数，便于高亮下标直接对应原文）：
/// 全角 ASCII（U+FF01–U+FF5E）→ 半角、全角空格 → 普通空格、ASCII 大写 → 小写。
pub fn normalize_text(input: &str) -> String {
    input
        .chars()
        .map(|c| {
            let cp = c as u32;
            let mapped = if (0xFF01..=0xFF5E).contains(&cp) {
                char::from_u32(cp - 0xFEE0).unwrap_or(c)
            } else if c == '\u{3000}' {
                ' '
            } else {
                c
            };
            if mapped.is_ascii_uppercase() {
                mapped.to_ascii_lowercase()
            } else {
                mapped
            }
        })
        .collect()
}

/// 查询词分隔符：空白、ASCII 标点与常见中文标点（引号内的内容不切分，作为短语整体匹配）
fn is_delimiter(c: char) -> bool {
    c.is_whitespace()
        || c.is_ascii_punctuation()
        || matches!(
            c,
            '，' | '。' | '、' | '；' | '：' | '！' | '？' | '（' | '）' | '【' | '】' | '《' | '》'
                | '「' | '」' | '『' | '』' | '·' | '…' | '—' | '～' | '￥'
        )
}

/// 解析查询：归一化 → 按空白/标点切词，支持双引号 "…" 或中文引号 “…” 内的短语；去重并保持顺序
pub fn parse_query(raw: &str) -> Vec<String> {
    let normalized = normalize_text(raw);
    let mut terms: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut in_quote = false;
    let mut quote_char: Option<char> = None;

    let flush = |current: &mut String, terms: &mut Vec<String>| {
        let t = current.trim().to_string();
        current.clear();
        if !t.is_empty() && !terms.contains(&t) {
            terms.push(t);
        }
    };

    for c in normalized.chars() {
        if in_quote {
            if Some(c) == quote_char || (c == '”' && quote_char == Some('“')) {
                in_quote = false;
                quote_char = None;
                flush(&mut current, &mut terms);
            } else {
                current.push(c);
            }
            continue;
        }
        if c == '"' || c == '“' {
            flush(&mut current, &mut terms);
            in_quote = true;
            quote_char = Some(c);
            continue;
        }
        if is_delimiter(c) {
            flush(&mut current, &mut terms);
        } else {
            current.push(c);
        }
    }
    flush(&mut current, &mut terms);
    terms
}

// ---------------------------------------------------------------------------
// 打分
// ---------------------------------------------------------------------------

/// 标题命中：完全相等 100，开头 60，包含 40（越靠前略高，最低 36）
fn score_title(norm: &str, term: &str) -> f64 {
    if norm == term {
        return 100.0;
    }
    if norm.starts_with(term) {
        return 60.0;
    }
    if let Some(byte_pos) = norm.find(term) {
        let char_pos = norm[..byte_pos].chars().count();
        return 40.0 - (char_pos.min(8) as f64) * 0.5;
    }
    0.0
}

/// 子项标题命中：完全相等 60，开头 40，包含 25（越靠前略高）
fn score_subtask_title(norm: &str, term: &str) -> f64 {
    if norm == term {
        return 60.0;
    }
    if norm.starts_with(term) {
        return 40.0;
    }
    if let Some(byte_pos) = norm.find(term) {
        let char_pos = norm[..byte_pos].chars().count();
        return 25.0 - (char_pos.min(8) as f64) * 0.3;
    }
    0.0
}

/// 描述 / 关联待办标题命中：包含 15
fn score_body(norm: &str, term: &str) -> f64 {
    if norm.contains(term) {
        15.0
    } else {
        0.0
    }
}

/// 文档对查询词打分：每个词取各字段最高分，多词相加；任意一个词未命中则返回 None（多词 AND）
fn score_doc(doc: &SearchDoc, terms: &[String]) -> Option<f64> {
    let mut total = 0.0;
    for term in terms {
        let score = match doc.category {
            DocCategory::Task | DocCategory::Repeat => {
                score_title(&doc.norm_title, term).max(score_body(&doc.norm_description, term))
            }
            DocCategory::Subtask => score_subtask_title(&doc.norm_title, term),
            DocCategory::Issue | DocCategory::Idea => {
                let linked_score = doc
                    .norm_linked
                    .as_deref()
                    .map(|l| score_body(l, term))
                    .unwrap_or(0.0);
                score_title(&doc.norm_title, term)
                    .max(score_body(&doc.norm_description, term))
                    .max(linked_score)
            }
        };
        if score <= 0.0 {
            return None;
        }
        total += score;
    }
    Some(total)
}

/// 返回命中的单条记录信息（位置、分数等由调用方组合）
pub fn search_all(state: &AppState, query: &str) -> AppResult<Vec<SearchResultItem>> {
    let terms = parse_query(query);
    if terms.is_empty() {
        return Ok(Vec::new());
    }
    let conn = state.conn()?;
    let docs = load_docs(&conn)?;

    let mut scored: Vec<(f64, SearchDoc)> = docs
        .into_iter()
        .filter_map(|doc| score_doc(&doc, &terms).map(|score| (score, doc)))
        .collect();

    scored.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.1.closed.cmp(&b.1.closed))
            .then_with(|| b.1.priority.cmp(&a.1.priority))
            .then_with(|| b.1.updated_at.cmp(&a.1.updated_at))
            .then_with(|| b.1.id.cmp(&a.1.id))
    });

    Ok(scored
        .into_iter()
        .take(MAX_RESULTS)
        .map(|(score, doc)| build_item(score, &doc, &terms))
        .collect())
}

fn build_item(score: f64, doc: &SearchDoc, terms: &[String]) -> SearchResultItem {
    let title_highlights = find_char_ranges(&doc.norm_title, terms);
    let (snippet, snippet_highlights) = match doc.category {
        DocCategory::Subtask => (String::new(), Vec::new()),
        DocCategory::Task | DocCategory::Repeat => build_snippet(&doc.description, terms),
        DocCategory::Issue | DocCategory::Idea => {
            let desc_matched = terms
                .iter()
                .any(|t| doc.norm_description.contains(t.as_str()));
            if !doc.description.is_empty() && (desc_matched || doc.linked.is_none()) {
                build_snippet(&doc.description, terms)
            } else if let Some(linked) = doc.linked.as_deref() {
                let source = format!("关联待办：{linked}");
                let (text, ranges) = build_snippet(&source, terms);
                (text, ranges)
            } else {
                build_snippet(&doc.description, terms)
            }
        }
    };
    SearchResultItem {
        category: doc.category.as_str().to_string(),
        id: doc.id,
        task_id: doc.task_id,
        title: doc.title.clone(),
        title_highlights,
        snippet,
        snippet_highlights,
        score,
        status: doc.status,
        closed: doc.closed,
        priority: doc.priority,
        updated_at: doc.updated_at.clone(),
        context: doc.context.clone(),
    }
}

// ---------------------------------------------------------------------------
// 高亮与摘要
// ---------------------------------------------------------------------------

fn merge_ranges(mut ranges: Vec<HighlightRange>) -> Vec<HighlightRange> {
    ranges.sort_by(|a, b| a.start.cmp(&b.start).then(a.end.cmp(&b.end)));
    let mut merged: Vec<HighlightRange> = Vec::new();
    for range in ranges {
        if let Some(last) = merged.last_mut() {
            if range.start <= last.end {
                if range.end > last.end {
                    last.end = range.end;
                }
                continue;
            }
        }
        merged.push(range);
    }
    merged
}

/// 在归一化文本中查找所有查询词（含短语）出现的字符区间，结果已排序合并
fn find_char_ranges(norm: &str, terms: &[String]) -> Vec<HighlightRange> {
    let mut ranges = Vec::new();
    for term in terms {
        if term.is_empty() {
            continue;
        }
        let mut from_byte = 0;
        while from_byte < norm.len() {
            let Some(rel) = norm[from_byte..].find(term.as_str()) else {
                break;
            };
            let byte_pos = from_byte + rel;
            let start = norm[..byte_pos].chars().count();
            let end = start + term.chars().count();
            ranges.push(HighlightRange { start, end });
            from_byte = byte_pos + term.len();
        }
    }
    merge_ranges(ranges)
}

/// 从文本生成命中摘要窗口与高亮区间（归一化 1:1，字符下标可直接对应原文）
fn build_snippet(source: &str, terms: &[String]) -> (String, Vec<HighlightRange>) {
    let chars: Vec<char> = source.chars().collect();
    let total = chars.len();
    if total == 0 {
        return (String::new(), Vec::new());
    }
    let norm = normalize_text(source);
    let matches = find_char_ranges(&norm, terms);

    let (win_start, win_end) = if let Some(first) = matches.first() {
        let mut start = first.start.saturating_sub(SNIPPET_BEFORE);
        let mut end = (start + SNIPPET_WINDOW).min(total);
        if first.end > end {
            end = first.end.min(total);
            start = end.saturating_sub(SNIPPET_WINDOW);
        }
        (start, end)
    } else {
        (0, total.min(SNIPPET_WINDOW))
    };

    let mut snippet = String::new();
    let mut offset = 0usize;
    if win_start > 0 {
        snippet.push('…');
        offset = 1;
    }
    for &c in &chars[win_start..win_end] {
        snippet.push(c);
    }
    if win_end < total {
        snippet.push('…');
    }

    let mut ranges = Vec::new();
    for r in matches {
        if r.end <= win_start || r.start >= win_end {
            continue;
        }
        let start = r.start.max(win_start) - win_start + offset;
        let end = r.end.min(win_end) - win_start + offset;
        if end > start {
            ranges.push(HighlightRange { start, end });
        }
    }
    (snippet, ranges)
}

// ---------------------------------------------------------------------------
// 文档读取
// ---------------------------------------------------------------------------

fn is_closed_work_item(kind: i64, status: i64) -> bool {
    match kind {
        WORK_ITEM_KIND_ISSUE => status == ISSUE_STATUS_RESOLVED || status == ISSUE_STATUS_CLOSED,
        WORK_ITEM_KIND_REQUIREMENT => {
            status == REQUIREMENT_STATUS_DONE || status == REQUIREMENT_STATUS_SHELVED
        }
        _ => false,
    }
}

fn load_docs(conn: &Connection) -> AppResult<Vec<SearchDoc>> {
    let mut docs: Vec<SearchDoc> = Vec::new();

    // 1) 普通待办（含未安排 / 无日期）：执行记录状态用于排序与展示
    {
        let mut stmt = conn.prepare(
            "SELECT t.id, t.title, t.description, t.updated_at, COALESCE(o.status, 0) \
             FROM tasks t \
             LEFT JOIN task_occurrences o ON o.task_id = t.id \
             WHERE t.task_type = 0 ORDER BY t.id ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })?;
        for row in rows {
            let (id, title, description, updated_at, status) = row?;
            docs.push(SearchDoc::new(
                DocCategory::Task,
                id,
                None,
                title,
                description,
                None,
                None,
                status,
                status != 0,
                1,
                updated_at,
            ));
        }
    }

    // 2) 周期任务模板
    {
        let mut stmt = conn.prepare(
            "SELECT id, title, description, updated_at, is_active FROM tasks WHERE task_type = 1 ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })?;
        for row in rows {
            let (id, title, description, updated_at, is_active) = row?;
            let active = is_active != 0;
            docs.push(SearchDoc::new(
                DocCategory::Repeat,
                id,
                None,
                title,
                description,
                None,
                None,
                if active { 0 } else { 2 },
                !active,
                1,
                updated_at,
            ));
        }
    }

    // 3) 待办子项（一层子项，仅普通待办）
    {
        let mut stmt = conn.prepare(
            "SELECT s.id, s.title, t.id, t.title, s.updated_at, o.status \
             FROM task_subtasks s \
             JOIN task_occurrences o ON o.id = s.occurrence_id \
             JOIN tasks t ON t.id = o.task_id \
             WHERE t.task_type = 0 ORDER BY s.id ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, i64>(5)?,
            ))
        })?;
        for row in rows {
            let (id, title, task_id, parent_title, updated_at, parent_status) = row?;
            docs.push(SearchDoc::new(
                DocCategory::Subtask,
                id,
                Some(task_id),
                title,
                String::new(),
                None,
                Some(parent_title),
                parent_status,
                parent_status != 0,
                1,
                updated_at,
            ));
        }
    }

    // 4) 问题跟进 / 想法清单（按当前空间隔离），并带出关联待办标题作为可搜索字段
    let ctx = workspace_service::current_context(conn)?;
    let mut linked_map: HashMap<i64, Vec<String>> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT source_work_item_id, title FROM tasks WHERE source_work_item_id IS NOT NULL ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (work_item_id, title) = row?;
            linked_map.entry(work_item_id).or_default().push(title);
        }
    }
    {
        let mut stmt = conn.prepare(
            "SELECT id, kind, title, description, status, priority, updated_at \
             FROM work_items WHERE workspace_id = ?1 ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([ctx.workspace_id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, String>(6)?,
            ))
        })?;
        for row in rows {
            let (id, kind, title, description, status, priority, updated_at) = row?;
            let category = if kind == WORK_ITEM_KIND_ISSUE {
                DocCategory::Issue
            } else {
                DocCategory::Idea
            };
            let linked = linked_map.get(&id).map(|titles| titles.join("、"));
            docs.push(SearchDoc::new(
                category,
                id,
                None,
                title,
                description,
                linked,
                None,
                status,
                is_closed_work_item(kind, status),
                priority,
                updated_at,
            ));
        }
    }

    Ok(docs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::migrations;
    use crate::models::task::CreateTaskInput;
    use crate::models::work_item::CreateWorkItemInput;
    use crate::services::task_service;
    use std::path::PathBuf;
    use std::sync::Mutex;

    fn test_state() -> AppState {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        migrations::run(&conn).unwrap();
        AppState {
            db: Mutex::new(conn),
            db_path: PathBuf::from(":memory:"),
        }
    }

    fn add_task(state: &AppState, title: &str, description: &str, subtasks: &[&str]) -> i64 {
        task_service::create_task(
            state,
            CreateTaskInput {
                title: title.to_string(),
                description: Some(description.to_string()),
                plan_date: Some("2099-12-26".into()),
                plan_time: None,
                due_date: None,
                due_time: None,
                reminder: None,
                subtasks: subtasks.iter().map(|s| s.to_string()).collect(),
            },
        )
        .unwrap()
        .id
    }

    fn add_work_item(state: &AppState, kind: i64, title: &str, description: &str) -> i64 {
        crate::services::work_item_service::create_work_item(
            state,
            CreateWorkItemInput {
                kind,
                title: title.to_string(),
                description: Some(description.to_string()),
                priority: None,
                status: None,
            },
        )
        .unwrap()
        .id
    }

    #[test]
    fn parse_query_normalizes_and_splits() {
        assert_eq!(parse_query("  ＡＢＣ　登录,  bug  "), vec!["abc", "登录", "bug"]);
        assert_eq!(parse_query("登录，按钮。"), vec!["登录", "按钮"]);
        assert_eq!(parse_query("\"登录 bug\" 按钮"), vec!["登录 bug", "按钮"]);
        assert_eq!(parse_query("“Mac 截图”工具"), vec!["mac 截图", "工具"]);
        // 去重保持顺序
        assert_eq!(parse_query("bug BUG bug"), vec!["bug"]);
        // 空 / 纯标点 → 无词
        assert!(parse_query("   ").is_empty());
        assert!(parse_query("，。！ ").is_empty());
        // 归一化 1:1 且转小写
        assert_eq!(normalize_text("ＡＢＣ　Abc　１２３"), "abc abc 123");
    }

    #[test]
    fn search_multi_terms_and_ranks_fields() {
        let state = test_state();
        let exact_desc = add_task(&state, "登录按钮无响应", "点击后页面报 BUG", &[]);
        let title_prefix = add_task(&state, "页面登录样式调整", "顺带修复 bug 列表", &[]);
        let no_bug = add_task(&state, "登录日志清理", "只保留最近 7 天", &[]);
        let issue = add_work_item(
            &state,
            WORK_ITEM_KIND_ISSUE,
            "页面登录流程优化",
            "修复 bug 并补充校验",
        );

        let results = search_all(&state, "登录 bug").unwrap();
        // 多词 AND：缺少 bug 的「登录日志清理」不出现
        assert!(results.iter().all(|r| r.id != no_bug));
        let ids: Vec<i64> = results.iter().map(|r| r.id).collect();
        for expected in [exact_desc, title_prefix, issue] {
            assert!(ids.contains(&expected), "应命中 {expected}，实际 {ids:?}");
        }
        // 标题开头命中（60）+ 描述命中（15）> 标题包含（约 38~40）+ 描述命中（15）
        assert_eq!(results[0].id, exact_desc);
        assert_eq!(results[0].category, "task");
        let top = &results[0];
        assert_eq!(top.title, "登录按钮无响应");
        // 标题高亮「登录」、摘要高亮「bug」（大小写不敏感，位置对应原文）
        assert_eq!(top.title_highlights, vec![HighlightRange { start: 0, end: 2 }]);
        let chars: Vec<char> = top.snippet.chars().collect();
        assert_eq!(
            top.snippet_highlights
                .iter()
                .map(|r| chars[r.start..r.end].iter().collect::<String>())
                .collect::<Vec<_>>(),
            vec!["BUG"]
        );

        // 标题完全相等得分最高
        let exact_title = search_all(&state, "登录按钮无响应").unwrap();
        assert_eq!(exact_title[0].id, exact_desc);
        assert!(exact_title[0].score > 60.0);

        // 大小写 / 全角归一化
        let fullwidth = search_all(&state, "ＢＵＧ").unwrap();
        assert!(fullwidth.iter().any(|r| r.id == exact_desc));
        assert_eq!(search_all(&state, "  ").unwrap().len(), 0);
        assert_eq!(search_all(&state, "不存在关键词").unwrap().len(), 0);
    }

    #[test]
    fn search_subtask_work_item_and_linked_task_title() {
        let state = test_state();
        let parent = add_task(&state, "开发截图软件", "按约定记录进展", &["检查登录按钮", "多屏适配"]);
        let idea = add_work_item(&state, WORK_ITEM_KIND_REQUIREMENT, "重构截图模块", "暂存想法");
        // 建立关联待办（模拟想法转待办）
        let linked_task = add_task(&state, "实现截图流程", "", &[]);
        {
            let conn = state.conn().unwrap();
            conn.execute(
                "UPDATE tasks SET source_work_item_id = ?1 WHERE id = ?2",
                [idea, linked_task],
            )
            .unwrap();
        }

        // 子项结果：类别 subtask，带父任务 ID 与上下文，标题高亮
        let sub = search_all(&state, "登录按钮").unwrap();
        let sub_item = sub
            .iter()
            .find(|r| r.category == "subtask")
            .expect("应命中子项");
        assert_eq!(sub_item.title, "检查登录按钮");
        assert_eq!(sub_item.task_id, Some(parent));
        assert_eq!(sub_item.context.as_deref(), Some("开发截图软件"));
        assert_eq!(
            sub_item.title_highlights,
            vec![HighlightRange { start: 2, end: 6 }]
        );

        // 清单条目可被关联待办标题命中，摘要来自「关联待办：…」并高亮
        let linked = search_all(&state, "截图流程").unwrap();
        let idea_item = linked
            .iter()
            .find(|r| r.category == "idea" && r.id == idea)
            .expect("想法应通过关联待办标题命中");
        assert!(idea_item.snippet.starts_with("关联待办："));
        // 「关联待办：实现截图流程」中「截图流程」从第 7 个字符开始
        assert_eq!(
            idea_item.snippet_highlights,
            vec![HighlightRange { start: 7, end: 11 }]
        );

        // 已完成的清单条目同分时排在未完成之后
        let open_issue = add_work_item(&state, WORK_ITEM_KIND_ISSUE, "导出图片失败", "出现报错");
        let closed_issue = add_work_item(&state, WORK_ITEM_KIND_ISSUE, "导出图片失败", "出现报错");
        crate::services::work_item_service::update_work_item(
            &state,
            crate::models::work_item::UpdateWorkItemInput {
                id: closed_issue,
                title: "导出图片失败".into(),
                description: None,
                priority: None,
                status: Some(ISSUE_STATUS_RESOLVED),
            },
        )
        .unwrap();
        let res = search_all(&state, "导出图片失败").unwrap();
        let pos_open = res.iter().position(|r| r.id == open_issue).unwrap();
        let pos_closed = res.iter().position(|r| r.id == closed_issue).unwrap();
        assert!(pos_open < pos_closed, "未解决应排在已解决之前");

        // 只命中父任务标题时，不会把子项也带出来
        let parent_hits = search_all(&state, "开发截图软件").unwrap();
        assert!(parent_hits.iter().any(|r| r.id == parent && r.category == "task"));
        assert!(parent_hits.iter().all(|r| r.category != "subtask"));
    }
}

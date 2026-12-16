use lunar_lite::{lunar_month_days, solar_to_lunar, LunarDate, SolarDate};

/// 农历月份中文名（与 lunar-lite / 常用日历保持一致：正月 … 十二月）
const MONTH_NAMES: [&str; 12] = [
    "正月", "二月", "三月", "四月", "五月", "六月", "七月", "八月", "九月", "十月", "十一月", "十二月",
];

/// 农历日期中文名（初一 … 三十）
const DAY_NAMES: [&str; 30] = [
    "初一", "初二", "初三", "初四", "初五", "初六", "初七", "初八", "初九", "初十", "十一", "十二",
    "十三", "十四", "十五", "十六", "十七", "十八", "十九", "二十", "廿一", "廿二", "廿三", "廿四",
    "廿五", "廿六", "廿七", "廿八", "廿九", "三十",
];

/// 公历 → 农历（仅支持 lunar-lite 表数据范围，超出范围返回 None）
pub fn to_lunar(year: i32, month: u32, day: u32) -> Option<LunarDate> {
    if !(1..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    solar_to_lunar(SolarDate {
        year,
        month: month as u8,
        day: day as u8,
    })
    .ok()
}

/// 某农历月的天数（29 或 30）
pub fn month_days(year: i32, month: u8, is_leap_month: bool) -> Option<u8> {
    lunar_month_days(year, month, is_leap_month).ok()
}

/// 农历月份数字 1..=12 → 中文月名（正月、二月…十二月）
pub fn lunar_month_name(month: u32) -> &'static str {
    month
        .checked_sub(1)
        .and_then(|i| MONTH_NAMES.get(i as usize))
        .copied()
        .unwrap_or("?")
}

/// 农历日期数字 1..=30 → 中文日名（初一…三十）
pub fn lunar_day_name(day: u32) -> &'static str {
    day.checked_sub(1)
        .and_then(|i| DAY_NAMES.get(i as usize))
        .copied()
        .unwrap_or("?")
}

/// 日历格显示的农历文本：初一显示月名（正月 / 闰四月…），其余显示日名（初二…三十）
pub fn day_label(lunar: &LunarDate) -> String {
    if lunar.day == 1 {
        lunar.chinese_month_name().to_string()
    } else {
        lunar.chinese_day_name().to_string()
    }
}

/// 完整农历日期文本，例如「正月初一」「闰四月初八」
pub fn full_label(lunar: &LunarDate) -> String {
    format!("{}{}", lunar.chinese_month_name(), lunar.chinese_day_name())
}

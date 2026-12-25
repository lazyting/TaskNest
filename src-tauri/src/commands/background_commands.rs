use std::fs;
use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use tauri::{AppHandle, Emitter, State};

use crate::commands::settings_commands::emit_settings_events;
use crate::error::{AppError, AppResult};
use crate::models::settings::AppSettings;
use crate::services::settings_service;
use crate::AppState;

/// 自定义背景图大小上限（解码后的原始字节数）
const MAX_BACKGROUND_BYTES: usize = 8 * 1024 * 1024;

/// 背景图目录：数据目录下的 backgrounds/（与 todo.db 同级）
fn backgrounds_dir(state: &AppState) -> AppResult<PathBuf> {
    let base = state
        .db_path
        .parent()
        .ok_or_else(|| AppError::System("无法定位数据目录".into()))?;
    let dir = base.join("backgrounds");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn ext_for_mime(mime: &str) -> AppResult<&'static str> {
    match mime {
        "image/png" => Ok("png"),
        "image/jpeg" | "image/jpg" => Ok("jpg"),
        "image/webp" => Ok("webp"),
        "image/bmp" => Ok("bmp"),
        _ => Err(AppError::Validation(
            "仅支持 PNG、JPG、WebP、BMP 格式的图片".into(),
        )),
    }
}

fn mime_for_ext(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        _ => None,
    }
}

/// 校验图片文件头与扩展名一致，避免把非图片数据或伪装文件写入数据目录
fn validate_image_bytes(ext: &str, bytes: &[u8]) -> AppResult<()> {
    let ok = match ext {
        "png" => bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
        "jpg" => bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
        "webp" => {
            bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP"
        }
        "bmp" => bytes.starts_with(&[b'B', b'M']),
        _ => false,
    };
    if ok {
        Ok(())
    } else {
        Err(AppError::Validation("图片文件内容与格式不符，请重新选择".into()))
    }
}

/// 清理旧的背景图文件（只删除 backgrounds/ 下以 bg. 开头的文件）
fn remove_old_background_files(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("bg.") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// 解析并校验前端传来的 data URL，返回（扩展名, 图片字节）
fn decode_image_data_url(data_url: &str) -> AppResult<(&'static str, Vec<u8>)> {
    let (meta, payload) = data_url
        .split_once(',')
        .ok_or_else(|| AppError::Validation("图片数据格式无效".into()))?;
    let mime = meta
        .strip_prefix("data:")
        .and_then(|s| s.strip_suffix(";base64"))
        .ok_or_else(|| AppError::Validation("仅支持 base64 编码的图片数据".into()))?;
    let ext = ext_for_mime(mime)?;

    let bytes = STANDARD
        .decode(payload.trim())
        .map_err(|_| AppError::Validation("图片数据解码失败".into()))?;
    if bytes.is_empty() {
        return Err(AppError::Validation("图片内容为空".into()));
    }
    if bytes.len() > MAX_BACKGROUND_BYTES {
        return Err(AppError::Validation(format!(
            "图片过大（{} KB），最大支持 8 MB",
            bytes.len() / 1024
        )));
    }
    validate_image_bytes(ext, &bytes)?;
    Ok((ext, bytes))
}

/// 将图片写入 backgrounds 目录（覆盖旧的 bg.* 文件），返回保存的文件名
fn store_background_file(dir: &Path, ext: &str, bytes: &[u8]) -> AppResult<String> {
    remove_old_background_files(dir);
    let filename = format!("bg.{ext}");
    fs::write(dir.join(&filename), bytes)?;
    Ok(filename)
}

/// 读取指定文件名的背景图并转为 data URL（文件不存在或文件名非法时返回 None）
fn read_background_file(dir: &Path, filename: &str) -> AppResult<Option<String>> {
    // 只允许 backgrounds 下的简单文件名，禁止路径穿越
    if filename.contains('/') || filename.contains('\\') || filename.contains("..") {
        return Ok(None);
    }
    let path = dir.join(filename);
    if !path.is_file() {
        return Ok(None);
    }
    let ext = filename.rsplit('.').next().unwrap_or("");
    let Some(mime) = mime_for_ext(ext) else {
        return Ok(None);
    };
    let bytes = fs::read(&path)?;
    if bytes.is_empty() || bytes.len() > MAX_BACKGROUND_BYTES {
        return Ok(None);
    }
    Ok(Some(format!("data:{mime};base64,{}", STANDARD.encode(bytes))))
}

/// 保存自定义背景图：接收前端传来的 data URL，校验格式与大小后写入数据目录 backgrounds/bg.<ext>，
/// 并更新设置中的 background_image。图片不写入数据库，也不进入安装包。
#[tauri::command]
pub fn save_background_image(
    app: AppHandle,
    state: State<'_, AppState>,
    data_url: String,
) -> AppResult<AppSettings> {
    {
        let conn = state.conn()?;
        settings_service::ensure_unlocked(&conn)?;
    }

    let (ext, bytes) = decode_image_data_url(&data_url)?;
    let dir = backgrounds_dir(&state)?;
    let filename = store_background_file(&dir, ext, &bytes)?;

    let conn = state.conn()?;
    settings_service::set_raw(&conn, "background_image", &filename)?;
    let settings = settings_service::load_settings(&conn)?;
    drop(conn);
    emit_settings_events(&app, &settings);
    let _ = app.emit("background:changed", ());
    Ok(settings)
}

/// 读取当前自定义背景图，返回 data URL（未设置或文件不存在时返回 None）
#[tauri::command]
pub fn get_background_image(state: State<'_, AppState>) -> AppResult<Option<String>> {
    let filename = {
        let conn = state.conn()?;
        settings_service::load_settings(&conn)?.background_image
    };
    let Some(filename) = filename else {
        return Ok(None);
    };
    let dir = backgrounds_dir(&state)?;
    read_background_file(&dir, &filename)
}

/// 移除自定义背景图：删除文件并清空设置
#[tauri::command]
pub fn remove_background_image(app: AppHandle, state: State<'_, AppState>) -> AppResult<AppSettings> {
    {
        let conn = state.conn()?;
        settings_service::ensure_unlocked(&conn)?;
    }
    let dir = backgrounds_dir(&state)?;
    remove_old_background_files(&dir);

    let conn = state.conn()?;
    settings_service::set_raw(&conn, "background_image", "")?;
    let settings = settings_service::load_settings(&conn)?;
    drop(conn);
    emit_settings_events(&app, &settings);
    let _ = app.emit("background:changed", ());
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG_HEADER: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];
    const JPG_HEADER: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3];

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tasknest_bg_test_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn decode_accepts_supported_images_and_rejects_invalid() {
        let png = format!("data:image/png;base64,{}", STANDARD.encode(PNG_HEADER));
        let (ext, bytes) = decode_image_data_url(&png).unwrap();
        assert_eq!(ext, "png");
        assert_eq!(bytes, PNG_HEADER);

        let jpg = format!("data:image/jpeg;base64,{}", STANDARD.encode(JPG_HEADER));
        let (ext, _) = decode_image_data_url(&jpg).unwrap();
        assert_eq!(ext, "jpg");

        let svg = format!("data:image/svg+xml;base64,{}", STANDARD.encode(b"<svg/>"));
        assert!(decode_image_data_url(&svg).is_err());

        // PNG 扩展名但内容不是 PNG 文件头
        let fake = format!("data:image/png;base64,{}", STANDARD.encode(JPG_HEADER));
        assert!(decode_image_data_url(&fake).is_err());

        assert!(decode_image_data_url("not-a-data-url").is_err());
    }

    #[test]
    fn store_and_read_round_trip_replaces_old_file() {
        let dir = temp_dir("roundtrip");
        let name = store_background_file(&dir, "png", PNG_HEADER).unwrap();
        assert_eq!(name, "bg.png");
        let loaded = read_background_file(&dir, &name).unwrap().unwrap();
        assert!(loaded.starts_with("data:image/png;base64,"));

        // 更换为 jpg 后旧的 bg.png 被清理
        let name2 = store_background_file(&dir, "jpg", JPG_HEADER).unwrap();
        assert_eq!(name2, "bg.jpg");
        assert!(!dir.join("bg.png").exists());
        let loaded2 = read_background_file(&dir, &name2).unwrap().unwrap();
        assert!(loaded2.starts_with("data:image/jpeg;base64,"));

        // 路径穿越与不存在文件返回 None
        assert!(read_background_file(&dir, "../todo.db").unwrap().is_none());
        assert!(read_background_file(&dir, "bg.webp").unwrap().is_none());

        let _ = fs::remove_dir_all(&dir);
    }
}

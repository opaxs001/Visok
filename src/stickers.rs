use crate::accounts;
use std::collections::HashSet;
use std::io::Read;
use std::path::PathBuf;
use std::sync::mpsc::Sender;

pub struct StickerReady {
    pub url: String,
    pub path: String,
}

fn fnv_hash(text: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn extension_for(url: &str, content_type: Option<&str>) -> String {
    if let Some(ct) = content_type {
        let ct = ct.to_lowercase();
        if ct.contains("png") {
            return "png".into();
        }
        if ct.contains("jpeg") || ct.contains("jpg") {
            return "jpg".into();
        }
        if ct.contains("gif") {
            return "gif".into();
        }
        if ct.contains("webp") {
            return "webp".into();
        }
    }
    let lower = url.to_lowercase();
    for ext in ["png", "jpg", "jpeg", "gif", "webp"] {
        if lower.contains(&format!(".{ext}")) {
            return ext.into();
        }
    }
    "png".into()
}

/// Ruta en caché de un sticker ya descargado, si existe.
pub fn cached(url: &str) -> Option<String> {
    let dir = accounts::stickers_dir();
    let prefix = fnv_hash(url);
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.starts_with(&prefix) {
                    return Some(path.to_string_lossy().to_string());
                }
            }
        }
    }
    None
}

pub fn spawn_downloads(urls: Vec<String>, sender: Sender<StickerReady>) {
    std::thread::spawn(move || {
        let mut seen = HashSet::new();
        for url in urls {
            if !seen.insert(url.clone()) {
                continue;
            }
            if let Some(path) = cached(&url) {
                let _ = sender.send(StickerReady { url, path });
                continue;
            }
            if let Ok(path) = download(&url) {
                let _ = sender.send(StickerReady { url, path });
            }
        }
    });
}

fn download(url: &str) -> Result<String, String> {
    let response = ureq::get(url)
        .set("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Visok")
        .call()
        .map_err(|e| format!("{e}"))?;
    let content_type = response.header("Content-Type").map(|s| s.to_string());
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(16 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{e}"))?;
    if bytes.is_empty() {
        return Err("Respuesta vacía".to_string());
    }
    let dir = accounts::stickers_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{e}"))?;
    let ext = extension_for(url, content_type.as_deref());
    let path: PathBuf = dir.join(format!("{}.{}", fnv_hash(url), ext));
    std::fs::write(&path, &bytes).map_err(|e| format!("{e}"))?;
    Ok(path.to_string_lossy().to_string())
}

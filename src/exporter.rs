use crate::store::Store;
use std::path::Path;

fn csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn export_records_csv(store: &Store, section: &str, path: &Path) -> Result<(), String> {
    let rows = store.sections.get(section).cloned().unwrap_or_default();
    let mut out = String::from("fecha,descripcion,enlace\n");
    for (date, label, url) in &rows {
        out.push_str(&csv_field(date));
        out.push(',');
        out.push_str(&csv_field(label));
        out.push(',');
        out.push_str(&csv_field(url));
        out.push('\n');
    }
    std::fs::write(path, out).map_err(|e| format!("{e}"))
}

pub fn export_records_json(store: &Store, section: &str, path: &Path) -> Result<(), String> {
    let rows = store.sections.get(section).cloned().unwrap_or_default();
    let items: Vec<serde_json::Value> = rows
        .iter()
        .map(|(date, label, url)| {
            serde_json::json!({"fecha": date, "descripcion": label, "enlace": url})
        })
        .collect();
    let text = serde_json::to_string_pretty(&items).map_err(|e| format!("{e}"))?;
    std::fs::write(path, text).map_err(|e| format!("{e}"))
}

pub fn export_watches_csv(store: &Store, path: &Path) -> Result<(), String> {
    let mut out = String::from("fecha,enlace,id_video\n");
    for (date, url) in &store.watches {
        out.push_str(&csv_field(date));
        out.push(',');
        out.push_str(&csv_field(url));
        out.push(',');
        out.push_str(&csv_field(&crate::store::video_id(url)));
        out.push('\n');
    }
    std::fs::write(path, out).map_err(|e| format!("{e}"))
}

pub fn export_watches_json(store: &Store, path: &Path) -> Result<(), String> {
    let items: Vec<serde_json::Value> = store
        .watches
        .iter()
        .map(|(date, url)| {
            serde_json::json!({
                "fecha": date,
                "enlace": url,
                "id_video": crate::store::video_id(url)
            })
        })
        .collect();
    let text = serde_json::to_string_pretty(&items).map_err(|e| format!("{e}"))?;
    std::fs::write(path, text).map_err(|e| format!("{e}"))
}

pub fn export_chat(store: &Store, chat: &str, format: &str, path: &Path) -> Result<(), String> {
    let rows = store.conversation_all(chat).map_err(|e| format!("{e}"))?;
    match format {
        "csv" => {
            let mut out = String::from("fecha,remitente,tipo,contenido\n");
            for m in &rows {
                out.push_str(&csv_field(&m.date));
                out.push(',');
                out.push_str(&csv_field(&m.sender));
                out.push(',');
                out.push_str(&csv_field(&m.kind));
                out.push(',');
                out.push_str(&csv_field(&m.body));
                out.push('\n');
            }
            std::fs::write(path, out).map_err(|e| format!("{e}"))
        }
        "txt" => {
            let mut out = format!("Conversación con {chat}\n\n");
            for m in &rows {
                out.push_str(&format!("[{}] {}: {}\n", m.date, m.sender, m.body));
            }
            std::fs::write(path, out).map_err(|e| format!("{e}"))
        }
        _ => {
            let items: Vec<serde_json::Value> = rows
                .iter()
                .map(|m| {
                    serde_json::json!({
                        "fecha": m.date,
                        "remitente": m.sender,
                        "tipo": m.kind,
                        "contenido": m.body,
                        "sticker": m.sticker
                    })
                })
                .collect();
            let text = serde_json::to_string_pretty(&items).map_err(|e| format!("{e}"))?;
            std::fs::write(path, text).map_err(|e| format!("{e}"))
        }
    }
}

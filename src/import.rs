use crate::store::Store;
use serde_json::Value;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use zip::ZipArchive;

pub enum ImportEvent {
    Progress(String),
    Done(Result<Store, String>),
}

const MAX_ZIP_BYTES: u64 = 512 * 1024 * 1024;
const MAX_ENTRIES: usize = 10000;

pub fn spawn_import(path: PathBuf, sender: Sender<ImportEvent>) {
    std::thread::spawn(move || {
        let result = do_import(&path, &sender);
        let _ = sender.send(ImportEvent::Done(result));
    });
}

fn do_import(path: &Path, sender: &Sender<ImportEvent>) -> Result<Store, String> {
    let _ = sender.send(ImportEvent::Progress("Leyendo archivo…".to_string()));
    let data: Value = if is_zip(path) {
        read_zip_json(path, sender)?
    } else {
        read_json_file(path)?
    };
    let _ = sender.send(ImportEvent::Progress("Analizando datos…".to_string()));
    Store::from_value(data).map_err(|e| e.to_string())
}

fn is_zip(path: &Path) -> bool {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
    {
        return true;
    }
    // Algunas descargas de TikTok llegan sin extensión: se detecta la firma ZIP.
    let mut magic = [0u8; 4];
    match File::open(path).and_then(|mut f| f.read_exact(&mut magic).map(|_| f)) {
        Ok(_) => magic.starts_with(b"PK"),
        Err(_) => false,
    }
}

fn read_json_file(path: &Path) -> Result<Value, String> {
    let file = File::open(path).map_err(|e| format!("No se pudo abrir el archivo: {e}"))?;
    let reader = std::io::BufReader::new(file);
    serde_json::from_reader(reader)
        .map_err(|e| format!("El archivo no es un JSON válido ({e}). Comprueba que sea la exportación de TikTok sin modificar."))
}

fn is_safe_zip_path(name: &str) -> bool {
    if name.starts_with('/') || name.starts_with('\\') {
        return false;
    }
    let bytes = name.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        return false;
    }
    for component in name.split(['/', '\\']) {
        if component == ".." {
            return false;
        }
    }
    true
}

fn read_zip_json(path: &Path, sender: &Sender<ImportEvent>) -> Result<Value, String> {
    let file = File::open(path).map_err(|e| format!("No se pudo abrir el ZIP: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("El archivo no es un ZIP válido: {e}"))?;
    let total = archive.len();
    if total > MAX_ENTRIES {
        return Err(format!("El ZIP contiene demasiados archivos ({total})."));
    }
    let mut candidates: Vec<(String, usize, u64)> = Vec::new();
    let mut total_size: u64 = 0;
    for i in 0..total {
        let (name, size) = {
            let entry = archive
                .by_index(i)
                .map_err(|e| format!("Error al leer el ZIP: {e}"))?;
            (entry.name().to_string(), entry.size())
        };
        total_size = total_size.saturating_add(size);
        if total_size > MAX_ZIP_BYTES {
            return Err("El ZIP supera el tamaño máximo permitido.".to_string());
        }
        if !is_safe_zip_path(&name) {
            continue;
        }
        if name.to_lowercase().ends_with(".json") {
            candidates.push((name, i, size));
        }
    }
    if candidates.is_empty() {
        return Err("El ZIP no contiene archivos JSON.".to_string());
    }
    candidates.sort_by(|a, b| {
        let a_pref = a.0.to_lowercase().contains("user_data");
        let b_pref = b.0.to_lowercase().contains("user_data");
        b_pref.cmp(&a_pref).then_with(|| b.2.cmp(&a.2))
    });
    let (name, index, _) = candidates.into_iter().next().unwrap();
    let _ = sender.send(ImportEvent::Progress(format!("Extrayendo {name}…")));
    let mut entry = archive
        .by_index(index)
        .map_err(|e| format!("Error al extraer del ZIP: {e}"))?;
    let mut bytes = Vec::new();
    entry
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Error al leer el JSON: {e}"))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("El JSON no es válido: {e}"))
}

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountRecord {
    pub id: String,
    pub name: String,
    pub path: String,
    pub owner: String,
    pub added: String,
    pub last_opened: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Registry {
    pub accounts: Vec<AccountRecord>,
    pub active_id: String,
    #[serde(default = "default_dark")]
    pub dark: bool,
}

fn default_dark() -> bool {
    true
}

/// Directorio de datos de Visok (%LOCALAPPDATA%\Visok en Windows).
pub fn data_dir() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        if !local.is_empty() {
            return PathBuf::from(local).join("Visok");
        }
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("visok");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("visok");
        }
    }
    PathBuf::from(".visok")
}

pub fn registry_path() -> PathBuf {
    data_dir().join("accounts.json")
}

pub fn stickers_dir() -> PathBuf {
    data_dir().join("stickers")
}

pub fn load_registry() -> Registry {
    let path = registry_path();
    if let Ok(bytes) = std::fs::read(&path) {
        if let Ok(reg) = serde_json::from_slice::<Registry>(&bytes) {
            return reg;
        }
    }
    Registry::default()
}

pub fn save_registry(reg: &Registry) -> std::io::Result<()> {
    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;
    let path = registry_path();
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(reg).unwrap_or_default())?;
    std::fs::rename(tmp, path)
}

fn fnv_hash(text: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

pub fn account_id(path: &str, owner: &str) -> String {
    fnv_hash(&format!("{path}\n{owner}"))
}

pub fn now_stamp() -> String {
    // Marca temporal simple sin dependencias externas.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}

/// Registra una cuenta importada. Devuelve (es_nueva, mensaje).
/// Si el mismo archivo ya está registrado, no duplica.
/// Si es el mismo usuario con otro archivo, actualiza la ruta (exportación más reciente).
pub fn register(reg: &mut Registry, path: &Path, owner: &str, display: &str) -> (bool, String) {
    let path_str = path.to_string_lossy().to_string();
    let canonical = std::fs::canonicalize(path)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| path_str.clone());
    // Duplicado exacto por ruta.
    if let Some(existing) = reg
        .accounts
        .iter_mut()
        .find(|a| a.path == path_str || a.path == canonical)
    {
        existing.last_opened = now_stamp();
        reg.active_id = existing.id.clone();
        return (false, "Esta cuenta ya estaba registrada.".to_string());
    }
    // Mismo usuario, archivo distinto: actualización a exportación más reciente.
    if !owner.is_empty() {
        if let Some(existing) = reg.accounts.iter_mut().find(|a| a.owner == owner) {
            existing.path = path_str;
            existing.last_opened = now_stamp();
            reg.active_id = existing.id.clone();
            return (
                false,
                "Cuenta actualizada con la exportación más reciente.".to_string(),
            );
        }
    }
    let id = account_id(&path_str, owner);
    let stamp = now_stamp();
    reg.accounts.push(AccountRecord {
        id: id.clone(),
        name: display.to_string(),
        path: path_str,
        owner: owner.to_string(),
        added: stamp.clone(),
        last_opened: stamp,
    });
    reg.active_id = id;
    (true, "Cuenta registrada.".to_string())
}

pub fn remove(reg: &mut Registry, id: &str) {
    reg.accounts.retain(|a| a.id != id);
    if reg.active_id == id {
        reg.active_id = reg
            .accounts
            .first()
            .map(|a| a.id.clone())
            .unwrap_or_default();
    }
}

pub fn rename(reg: &mut Registry, id: &str, name: &str) {
    if let Some(a) = reg.accounts.iter_mut().find(|a| a.id == id) {
        let trimmed = name.trim();
        if !trimmed.is_empty() {
            a.name = trimmed.to_string();
        }
    }
}

pub fn relocate(reg: &mut Registry, id: &str, new_path: &Path) {
    if let Some(a) = reg.accounts.iter_mut().find(|a| a.id == id) {
        a.path = new_path.to_string_lossy().to_string();
        a.last_opened = now_stamp();
    }
}

pub fn set_active(reg: &mut Registry, id: &str) {
    if reg.accounts.iter().any(|a| a.id == id) {
        reg.active_id = id.to_string();
        if let Some(a) = reg.accounts.iter_mut().find(|a| a.id == id) {
            a.last_opened = now_stamp();
        }
    }
}

pub fn is_missing(record: &AccountRecord) -> bool {
    !Path::new(&record.path).exists()
}

/// Intenta recuperar la ruta de una cuenta movida/renombrada buscando un
/// archivo con el mismo nombre junto al ejecutable o en su carpeta original.
pub fn recover_path(record: &AccountRecord) -> Option<PathBuf> {
    let file_name = Path::new(&record.path).file_name()?.to_string_lossy().to_string();
    if file_name.is_empty() {
        return None;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join(&file_name);
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    if let Some(dir) = Path::new(&record.path).parent() {
        let candidate = dir.join(&file_name);
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

use rusqlite::{Connection, Result as SqlResult, params, params_from_iter};
use serde_json::Value;
use std::{error::Error, fs::File, io::BufReader, path::Path};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub struct Store {
    db: Connection,
    pub owner: String,
    pub watches: Vec<(String, String)>,
    pub counts: [usize; 5],
    pub original: Value,
    pub sections: std::collections::HashMap<String, Vec<(String, String, String)>>,
}

pub struct Entry {
    pub id: i32,
    pub chat: String,
    pub sender: String,
    pub date: String,
    pub body: String,
    pub sticker: String,
    pub kind: String,
}

fn fold(text: &str) -> String {
    text.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

fn field<'a>(value: &'a Value, names: &[&str]) -> &'a str {
    value
        .as_object()
        .and_then(|map| {
            map.iter().find_map(|(k, v)| {
                names
                    .iter()
                    .any(|name| k.eq_ignore_ascii_case(name))
                    .then(|| v.as_str())
                    .flatten()
            })
        })
        .unwrap_or("")
}

/// Extrae el identificador numérico de un video de TikTok a partir de su URL.
pub fn video_id(url: &str) -> String {
    for marker in ["/video/", "/photo/"] {
        if let Some(pos) = url.find(marker) {
            let rest = &url[pos + marker.len()..];
            let id: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !id.is_empty() {
                return id;
            }
        }
    }
    let last = url.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    if !last.is_empty() && last.chars().all(|c| c.is_ascii_digit()) {
        last.to_string()
    } else {
        String::new()
    }
}

/// URL oficial de reproducción integrada (embed) de TikTok para un video.
pub fn embed_url(url: &str) -> String {
    let id = video_id(url);
    if id.is_empty() {
        url.to_string()
    } else {
        format!("https://www.tiktok.com/embed/v2/{id}")
    }
}

fn is_http(s: &str) -> bool {
    s.starts_with("https://") || s.starts_with("http://")
}

fn looks_like_image_url(s: &str) -> bool {
    if !is_http(s) {
        return false;
    }
    let lower = s.to_lowercase();
    lower.contains("sticker")
        || lower.contains("tiktokcdn")
        || lower.contains("byteimg")
        || lower.contains("p16-")
        || lower.contains("p19-")
        || lower.contains("p26-")
        || lower.ends_with(".png")
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".gif")
        || lower.ends_with(".webp")
}

fn looks_like_video_url(s: &str) -> bool {
    if !is_http(s) {
        return false;
    }
    let lower = s.to_lowercase();
    lower.contains("/video/") || lower.contains("tiktok.com/@") || lower.contains("vm.tiktok")
}

/// Clasifica un mensaje y devuelve (tipo, url_de_sticker_o_imagen).
fn classify_message(body: &str, sticker_field: &str, row: &Value) -> (String, String) {
    if !sticker_field.is_empty() {
        return ("sticker".to_string(), sticker_field.to_string());
    }
    let trimmed = body.trim();
    // Sticker solo cuando el propio mensaje lo declara («[Sticker] <url>»), no
    // cuando la URL aparece dentro de una frase normal.
    if is_sticker_marker(trimmed) {
        if let Some(url) = first_url(trimmed) {
            if looks_like_image_url(&url) {
                return ("sticker".to_string(), url);
            }
        }
    }
    if looks_like_image_url(trimmed) {
        return ("sticker".to_string(), trimmed.to_string());
    }
    // Un video compartido puede venir acompañado de texto («mira https://…/video/1»).
    if looks_like_video_url(trimmed) {
        return ("video".to_string(), String::new());
    }
    if let Some(url) = first_url(trimmed) {
        if looks_like_video_url(&url) {
            return ("video".to_string(), String::new());
        }
    }
    let msg_type = field(row, &["Type", "MessageType", "Kind", "ContentType"]).to_lowercase();
    if msg_type.contains("sticker") {
        return ("sticker".to_string(), String::new());
    }
    if msg_type.contains("video") {
        return ("video".to_string(), String::new());
    }
    if msg_type.contains("image") || msg_type.contains("photo") || msg_type.contains("picture") {
        return ("image".to_string(), String::new());
    }
    if is_http(trimmed) {
        return ("link".to_string(), String::new());
    }
    ("text".to_string(), String::new())
}

fn entry(row: &rusqlite::Row<'_>) -> SqlResult<Entry> {
    Ok(Entry {
        id: row.get(0)?,
        chat: row.get(1)?,
        sender: row.get(2)?,
        date: row.get(3)?,
        body: row.get(4)?,
        sticker: row.get(5)?,
        kind: row.get(6)?,
    })
}

/// Clasifica una ruta JSON en una sección conocida de la aplicación.
fn classify(path: &str) -> Option<&'static str> {
    let p = path.to_lowercase();
    if p.contains("off tiktok") || p.contains("off-tiktok") || p.contains("off_tiktok") {
        return Some("Actividad externa");
    }
    if p.contains("direct message") || p.contains("chat history") || p.contains("chat_history") {
        return Some("Mensajes");
    }
    if p.contains("watch history") || p.contains("watch_history") {
        return Some("Historial");
    }
    if p.contains("like list") || p.contains("likelist") || p.contains("liked video") {
        return Some("Me gusta");
    }
    if p.contains("favorite hashtag") || p.contains("favoritehashtag") {
        return Some("Hashtags y sonidos");
    }
    if p.contains("favorite sound") || p.contains("favoritesound") {
        return Some("Hashtags y sonidos");
    }
    if p.contains("favorite video") || p.contains("favoritevideo") || p.contains("favorite") {
        return Some("Favoritos");
    }
    if p.contains("search") {
        return Some("Búsquedas");
    }
    if p.contains("comment") {
        return Some("Comentarios");
    }
    if p.contains("post history") || p.contains("post_history") || p.starts_with("post /") {
        return Some("Publicaciones");
    }
    if p.contains("follower") {
        return Some("Seguidores");
    }
    if p.contains("following") {
        return Some("Seguidos");
    }
    if p.contains("block") {
        return Some("Cuentas bloqueadas");
    }
    if p.contains("collection") {
        return Some("Colecciones");
    }
    if p.contains("login") {
        return Some("Inicio de sesión");
    }
    if p.contains("device") {
        return Some("Dispositivos");
    }
    if p.contains("advertis") || p.contains("ad interest") || p.contains("ads ") {
        return Some("Publicidad");
    }
    if p.contains("status") || p.contains("security") {
        return Some("Seguridad");
    }
    if p.contains("live") {
        return Some("En vivos");
    }
    if p.contains("shop") || p.contains("purchase") || p.contains("order") {
        return Some("Compras");
    }
    if p.contains("hashtag") {
        return Some("Hashtags y sonidos");
    }
    if p.contains("sound") {
        return Some("Hashtags y sonidos");
    }
    if p.contains("share") {
        return Some("Videos compartidos");
    }
    None
}

impl Store {
    pub fn empty() -> Result<Self> {
        let db = Connection::open_in_memory()?;
        db.execute_batch("CREATE TABLE messages(id INTEGER PRIMARY KEY, chat TEXT NOT NULL, sender TEXT NOT NULL, stamp TEXT NOT NULL, body TEXT NOT NULL, searchable TEXT NOT NULL, sticker TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL DEFAULT 'text');
            CREATE INDEX chronological ON messages(chat,stamp,id DESC);")?;
        Ok(Self {
            db,
            owner: String::new(),
            watches: Vec::new(),
            counts: [0; 5],
            sections: std::collections::HashMap::new(),
            original: Value::Null,
        })
    }

    pub fn load(path: &Path) -> Result<Self> {
        let data: Value = serde_json::from_reader(BufReader::new(File::open(path)?))?;
        Self::from_value(data)
    }

    pub fn from_value(data: Value) -> Result<Self> {
        // La exportación puede no incluir mensajes directos; en ese caso se
        // importa el resto del contenido (historial, me gusta, búsquedas…).
        let direct = find_direct(&data);
        let mut store = Self::empty()?;
        store.owner = field(
            &data["Profile And Settings"]["Profile Info"]["ProfileMap"],
            &["userName", "uniqueId"],
        )
        .trim_start_matches('@')
        .to_owned();
        let list = |pointer: &str| {
            data.pointer(pointer)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        store.watches = list("/Your Activity/Watch History/VideoList")
            .iter()
            .map(|v| {
                (
                    field(v, &["Date"]).to_owned(),
                    field(v, &["Link", "URL"]).to_owned(),
                )
            })
            .collect();
        store.watches.sort_by(|a, b| b.0.cmp(&a.0));
        store.counts = [
            store.watches.len(),
            store
                .watches
                .iter()
                .map(|v| &v.1)
                .collect::<std::collections::HashSet<_>>()
                .len(),
            list("/Likes and Favorites/Like List/ItemFavoriteList").len(),
            list("/Likes and Favorites/Favorite Videos/FavoriteVideoList").len(),
            list("/Your Activity/Searches/SearchList").len(),
        ];

        fn walk(
            value: &Value,
            path: &mut Vec<String>,
            sections: &mut std::collections::HashMap<String, Vec<(String, String, String)>>,
            external: &mut Vec<Value>,
        ) {
            match value {
                Value::Object(map) => {
                    for (key, child) in map {
                        path.push(key.clone());
                        walk(child, path, sections, external);
                        path.pop();
                    }
                }
                Value::Array(rows) => {
                    let joined = path.join(" / ");
                    let Some(page) = classify(&joined) else {
                        return;
                    };
                    if page == "Mensajes" || page == "Historial" {
                        return;
                    }
                    if page == "Actividad externa" {
                        if external.iter().any(|previous| previous == value) {
                            return;
                        }
                        external.push(value.clone());
                    }
                    let subtype = path
                        .get(path.len().saturating_sub(2))
                        .cloned()
                        .unwrap_or_default();
                    let out = sections.entry(page.to_string()).or_default();
                    for row in rows {
                        let date = field(row, &["Date", "TimeStamp", "Timestamp"]).to_owned();
                        let link = field(row, &["Link", "URL", "VideoLink"]).to_owned();
                        let title = field(
                            row,
                            &[
                                "SearchTerm",
                                "UserName",
                                "DeviceModel",
                                "Event",
                                "Title",
                                "Description",
                                "Name",
                                "Content",
                            ],
                        )
                        .to_owned();
                        let info = if page == "Seguridad" || page == "Inicio de sesión" {
                            let system = field(row, &["DeviceSystem", "OS"]);
                            let network = field(row, &["NetworkType", "Network"]);
                            let carrier = field(row, &["Carrier"]);
                            let ip = field(row, &["IP", "IPAddress"]);
                            let masked = ip.split('.').take(2).collect::<Vec<_>>().join(".");
                            format!(
                                "{} · {} · {}{}",
                                system,
                                network,
                                carrier,
                                if ip.is_empty() {
                                    String::new()
                                } else {
                                    format!(" · {}.•••.•••", masked)
                                }
                            )
                        } else if page == "Actividad externa" {
                            field(row, &["Source"]).to_owned()
                        } else {
                            subtype.clone()
                        };
                        let name = if title.is_empty() {
                            if link.is_empty() {
                                subtype.clone()
                            } else {
                                "Contenido compartido".into()
                            }
                        } else {
                            title
                        };
                        out.push((date, format!("{name}  ·  {info}"), link));
                    }
                }
                _ => {}
            }
        }
        walk(&data, &mut Vec::new(), &mut store.sections, &mut Vec::new());
        let mut profile = Vec::new();
        fn profile_walk(value: &Value, path: &str, out: &mut Vec<(String, String, String)>) {
            match value {
                Value::Object(map) => {
                    for (key, v) in map {
                        profile_walk(v, &format!("{path} / {key}"), out)
                    }
                }
                Value::Array(_) => {}
                _ => out.push((
                    String::new(),
                    format!("{path}  ·  {}", value),
                    String::new(),
                )),
            }
        }
        if let Some(profile_data) = data.get("Profile And Settings") {
            for key in ["Profile Info", "Settings", "Autofill"] {
                if let Some(value) = profile_data.get(key) {
                    profile_walk(value, key, &mut profile)
                }
            }
        }
        store.sections.insert("Perfil y privacidad".into(), profile);
        store.original = data.clone();
        for rows in store.sections.values_mut() {
            rows.sort_by(|a, b| b.0.cmp(&a.0));
        }
        let tx = store.db.transaction()?;
        {
            let mut insert = tx.prepare(
                "INSERT INTO messages(chat,sender,stamp,body,searchable,sticker,kind) VALUES(?,?,?,?,?,?,?)",
            )?;
            let chats = match direct.as_ref() {
                Some(d) => d.get("ChatHistory").cloned().unwrap_or_else(|| (*d).clone()),
                None => Value::Null,
            };
            if let Some(map) = chats.as_object() {
                for (key, list) in map {
                    let Some(rows) = list.as_array() else {
                        continue;
                    };
                    let name = key.trim().trim_end_matches(':').trim();
                    let name = name
                        .strip_prefix("Chat History with ")
                        .unwrap_or(name)
                        .trim();
                    for row in rows {
                        let sender = field(row, &["From", "Sender"]);
                        let date = field(row, &["Date", "Timestamp"]);
                        let body = field(row, &["Content", "Message", "Text", "Link"]);
                        let sticker_field = field(
                            row,
                            &[
                                "Sticker",
                                "StickerUrl",
                                "StickerLink",
                                "StickerURL",
                                "StickerId",
                                "StickerID",
                            ],
                        );
                        let (kind, sticker) = classify_message(body, sticker_field, row);
                        let searchable = fold(&format!("{body} {sender} {name}"));
                        insert.execute(params![
                            name, sender, date, body, searchable, sticker, kind
                        ])?;
                    }
                }
            } else if let Some(list) = chats.as_array() {
                // Variante en array: cada elemento agrupa una conversación.
                for row in list {
                    let name = field(row, &["Conversation", "Conversation Title", "Chat", "Title", "Name"]);
                    let name = name
                        .trim()
                        .strip_prefix("Chat History with ")
                        .unwrap_or(name.trim())
                        .trim();
                    let messages = row
                        .get("Messages")
                        .or_else(|| row.get("ChatHistory"))
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_else(|| vec![row.clone()]);
                    for m in &messages {
                        let sender = field(m, &["From", "Sender"]);
                        let date = field(m, &["Date", "Timestamp"]);
                        let body = field(m, &["Content", "Message", "Text", "Link"]);
                        let sticker_field = field(
                            m,
                            &[
                                "Sticker",
                                "StickerUrl",
                                "StickerLink",
                                "StickerURL",
                                "StickerId",
                                "StickerID",
                            ],
                        );
                        let (kind, sticker) = classify_message(body, sticker_field, m);
                        let searchable = fold(&format!("{body} {sender} {name}"));
                        insert.execute(params![
                            name, sender, date, body, searchable, sticker, kind
                        ])?;
                    }
                }
            }
        }
        tx.commit()?;
        Ok(store)
    }

    pub fn chats(&self) -> SqlResult<Vec<(String, i32)>> {
        self.db
            .prepare(
                "SELECT chat,count(*) FROM messages GROUP BY chat ORDER BY max(stamp) DESC,chat",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    }
    pub fn conversation(&self, chat: &str) -> SqlResult<Vec<Entry>> {
        self.db.prepare("SELECT id,chat,sender,stamp,body,sticker,kind FROM messages WHERE chat=? ORDER BY stamp,id DESC")?
            .query_map([chat],entry)?.collect()
    }
    pub fn search(&self, query: &str) -> SqlResult<Vec<Entry>> {
        let normalized = fold(query);
        let terms: Vec<&str> = normalized.split_whitespace().take(32).collect();
        if terms.is_empty() {
            return Ok(Vec::new());
        }
        let conditions = vec!["instr(searchable,?)>0"; terms.len()].join(" AND ");
        let sql = format!(
            "SELECT id,chat,sender,stamp,body,sticker,kind FROM messages WHERE {conditions} ORDER BY instr(searchable,?)=0,stamp DESC,id LIMIT 250"
        );
        self.db
            .prepare(&sql)?
            .query_map(
                params_from_iter(terms.into_iter().chain([normalized.as_str()])),
                entry,
            )?
            .collect()
    }

    /// Videos compartidos dentro de las conversaciones (enlaces a videos).
    pub fn shared_videos(&self) -> SqlResult<Vec<Entry>> {
        self.db
            .prepare(
                "SELECT id,chat,sender,stamp,body,sticker,kind FROM messages WHERE kind='video' ORDER BY stamp DESC,id",
            )?
            .query_map([], entry)?
            .collect()
    }

    /// Mensajes con sticker/imagen referenciada (para descarga y caché).
    pub fn sticker_messages(&self) -> SqlResult<Vec<(i32, String)>> {
        self.db
            .prepare(
                "SELECT id,sticker FROM messages WHERE sticker<>'' ORDER BY id",
            )?
            .query_map([], |r| Ok((r.get::<_, i32>(0)?, r.get::<_, String>(1)?)))?
            .collect()
    }

    /// Estadísticas de una conversación: mensajes por participante.
    pub fn chat_participants(&self, chat: &str) -> SqlResult<Vec<(String, i32)>> {
        self.db
            .prepare(
                "SELECT sender,count(*) FROM messages WHERE chat=? GROUP BY sender ORDER BY count(*) DESC,sender",
            )?
            .query_map([chat], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    }

    /// Conteo de mensajes por tipo dentro de una conversación.
    pub fn chat_kinds(&self, chat: &str) -> SqlResult<Vec<(String, i32)>> {
        self.db
            .prepare(
                "SELECT kind,count(*) FROM messages WHERE chat=? GROUP BY kind ORDER BY count(*) DESC",
            )?
            .query_map([chat], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    }

    /// Primera y última marca temporal de una conversación.
    pub fn chat_range(&self, chat: &str) -> SqlResult<Option<(String, String)>> {
        self.db
            .prepare("SELECT min(stamp),max(stamp) FROM messages WHERE chat=?")?
            .query_row([chat], |r| {
                let first: Option<String> = r.get(0)?;
                let last: Option<String> = r.get(1)?;
                Ok(first.zip(last))
            })
    }

    /// Todos los mensajes de una conversación para exportar.
    pub fn conversation_all(&self, chat: &str) -> SqlResult<Vec<Entry>> {
        self.conversation(chat)
    }

    /// Agregados de todos los mensajes: (fecha, tipo, remitente).
    pub fn message_aggregates(&self) -> SqlResult<Vec<(String, String, String)>> {
        self.db
            .prepare("SELECT stamp,kind,sender FROM messages")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect()
    }

    /// Cuerpos de mensajes de una conversación (para emojis/palabras).
    pub fn conversation_bodies(&self, chat: &str) -> SqlResult<Vec<String>> {
        self.db
            .prepare("SELECT body FROM messages WHERE chat=?")?
            .query_map([chat], |r| r.get(0))?
            .collect()
    }
}

/// Localiza el apartado de mensajes directos entre las variantes de exportación
/// que TikTok ha usado con el tiempo.
fn find_direct(data: &Value) -> Option<Value> {
    const PATHS: [&str; 6] = [
        "/Direct Message/Direct Messages",
        "/Direct Messages",
        "/Direct Message",
        "/ChatHistory",
        "/Direct Messages/Direct Messages",
        "/Activity/Direct Messages",
    ];
    for path in PATHS {
        if let Some(found) = data.pointer(path) {
            if found.is_object() {
                return Some(found.clone());
            }
        }
    }
    for (key, value) in data.as_object()?.iter() {
        let lower = key.to_lowercase();
        if !(lower.contains("direct") || lower.contains("chat")) {
            continue;
        }
        if let Some(chats) = value.get("Direct Messages").or_else(|| value.get("ChatHistory")) {
            if chats.is_object() {
                return Some(chats.clone());
            }
        }
        if value.is_object() && value.get("ChatHistory").is_some() {
            return Some(value.clone());
        }
    }
    None
}

/// Devuelve la primera URL http(s) contenida en un texto.
fn first_url(text: &str) -> Option<String> {
    let start = text.find("http://").or_else(|| text.find("https://"))?;
    let rest = &text[start..];
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '"' || c == '<' || c == '>' || c == ']' || c == ')')
        .unwrap_or(rest.len());
    let url = rest[..end].trim_end_matches([',', '.', ';']);
    if url.len() > 8 {
        Some(url.to_string())
    } else {
        None
    }
}

fn is_sticker_marker(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.starts_with("[sticker") || lower.starts_with("sticker")
}

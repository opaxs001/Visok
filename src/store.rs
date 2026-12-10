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

fn entry(row: &rusqlite::Row<'_>) -> SqlResult<Entry> {
    Ok(Entry {
        id: row.get(0)?,
        chat: row.get(1)?,
        sender: row.get(2)?,
        date: row.get(3)?,
        body: row.get(4)?,
    })
}

impl Store {
    pub fn empty() -> Result<Self> {
        let db = Connection::open_in_memory()?;
        db.execute_batch("CREATE TABLE messages(id INTEGER PRIMARY KEY, chat TEXT NOT NULL, sender TEXT NOT NULL, stamp TEXT NOT NULL, body TEXT NOT NULL, searchable TEXT NOT NULL);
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
        let direct = data
            .pointer("/Direct Message/Direct Messages")
            .or_else(|| data.get("Direct Messages"))
            .or_else(|| data.get("ChatHistory").map(|_| &data))
            .ok_or("No se encontró el apartado de mensajes directos de TikTok.")?;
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
                    let key = joined.to_lowercase();
                    let page = if key.contains("off tiktok") {
                        "Actividad externa"
                    } else if key.contains("direct message") {
                        "Mensajes"
                    } else if key.contains("watch history") {
                        "Historial"
                    } else if key.contains("like list") {
                        "Me gusta"
                    } else if key.contains("favorite") {
                        "Favoritos"
                    } else if key.contains("search") {
                        "Búsquedas"
                    } else if key.contains("following")
                        || key.contains("follower")
                        || key.contains("block list")
                    {
                        "Contactos"
                    } else if key.contains("login")
                        || key.contains("status")
                        || key.contains("device")
                    {
                        "Seguridad"
                    } else if key.starts_with("post /") {
                        "Publicaciones"
                    } else {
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
                        let info = if page == "Seguridad" {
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
                "INSERT INTO messages(chat,sender,stamp,body,searchable) VALUES(?,?,?,?,?)",
            )?;
            let chats = direct.get("ChatHistory").unwrap_or(direct);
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
                        let searchable = fold(&format!("{body} {sender} {name}"));
                        insert.execute(params![name, sender, date, body, searchable])?;
                    }
                }
            } else if !chats.is_null() {
                return Err("Formato de conversaciones desconocido.".into());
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
        self.db.prepare("SELECT id,chat,sender,stamp,body FROM messages WHERE chat=? ORDER BY stamp,id DESC")?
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
            "SELECT id,chat,sender,stamp,body FROM messages WHERE {conditions} ORDER BY instr(searchable,?)=0,stamp DESC,id LIMIT 250"
        );
        self.db
            .prepare(&sql)?
            .query_map(
                params_from_iter(terms.into_iter().chain([normalized.as_str()])),
                entry,
            )?
            .collect()
    }
}

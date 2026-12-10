#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod accounts;
mod exporter;
mod import;
mod measure;
mod player;
mod stats;
mod stickers;
mod store;
#[cfg(test)]
mod tests;
mod ui;

use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    env,
    error::Error,
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc,
};
use store::{Entry, Store};
use ui::{Account, Bar, ChatWindow, Contact, Message, Stat, TreeNode, Watch};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type State = Rc<RefCell<Store>>;

fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    Rc::new(VecModel::from(rows)).into()
}

fn extract_link(body: &str) -> String {
    body.split_whitespace()
        .find(|s| s.starts_with("https://") || s.starts_with("http://"))
        .unwrap_or("")
        .trim_end_matches([')', ']', '.', ','])
        .to_string()
}

struct Background {
    import_rx: Option<mpsc::Receiver<import::ImportEvent>>,
    import_path: Option<PathBuf>,
    sticker_rx: Option<mpsc::Receiver<stickers::StickerReady>>,
}
type BackgroundState = Rc<RefCell<Background>>;

struct TreeState {
    root: serde_json::Value,
    expanded: HashSet<String>,
    selected: String,
}
type TreeStateRef = Rc<RefCell<TreeState>>;

#[derive(Clone)]
struct Ctx {
    state: State,
    registry: Rc<RefCell<accounts::Registry>>,
    player: player::PlayerState,
    messages_model: Rc<RefCell<Option<Rc<VecModel<Message>>>>>,
    pending_stickers: Rc<RefCell<HashMap<String, Vec<i32>>>>,
    playlist: Rc<RefCell<Vec<String>>>,
    tree: TreeStateRef,
    bg: BackgroundState,
}

fn show_messages(ui: &ChatWindow, db: &Store, rows: Vec<Entry>, ctx: &Ctx) {
    let mut to_download: Vec<String> = Vec::new();
    let mut pending = ctx.pending_stickers.borrow_mut();
    let messages: Vec<Message> = rows
        .into_iter()
        .map(|m| {
            let link = extract_link(&m.body);
            let cached = if m.sticker.is_empty() {
                None
            } else {
                let found = stickers::cached(&m.sticker);
                if found.is_none() {
                    pending.entry(m.sticker.clone()).or_default().push(m.id);
                    to_download.push(m.sticker.clone());
                }
                found
            };
            let image = cached
                .as_deref()
                .and_then(|p| slint::Image::load_from_path(std::path::Path::new(p)).ok())
                .unwrap_or_default();
            Message {
                has_image: cached.is_some(),
                key: m.id,
                chat: m.chat.clone().into(),
                mine: !db.owner.is_empty()
                    && m.sender
                        .trim_start_matches('@')
                        .eq_ignore_ascii_case(&db.owner),
                sender: m.sender.clone().into(),
                stamp: m.date.clone().into(),
                link: link.into(),
                body: m.body.clone().into(),
                image,
                sticker: !m.sticker.is_empty() || m.kind == "sticker" || m.kind == "image",
                kind: m.kind.clone().into(),
            }
        })
        .collect();
    drop(pending);
    let model_rc = Rc::new(VecModel::from(messages));
    *ctx.messages_model.borrow_mut() = Some(model_rc.clone());
    ui.set_messages(model_rc.into());
    if !to_download.is_empty() {
        let (tx, rx) = mpsc::channel();
        stickers::spawn_downloads(to_download, tx);
        ctx.bg.borrow_mut().sticker_rx = Some(rx);
    }
}

fn conversation(
    ui: &ChatWindow,
    db: &Store,
    name: &str,
    target: Option<i32>,
    ctx: &Ctx,
) -> Result<()> {
    let rows = db.conversation(name)?;
    let index = match target {
        Some(id) => rows
            .iter()
            .position(|m| m.id == id)
            .ok_or("El mensaje no está en la conversación.")?,
        None => rows.len().saturating_sub(1),
    };
    ui.set_page("Mensajes".into());
    ui.set_query("".into());
    ui.set_searching(false);
    ui.set_active_chat(name.into());
    ui.set_info(format!("{} mensajes", rows.len()).into());
    ui.set_selected(target.unwrap_or(-1));
    show_messages(ui, db, rows, ctx);
    ui.invoke_reveal(index as i32);
    Ok(())
}

fn search(ui: &ChatWindow, db: &Store, q: &str, ctx: &Ctx) -> Result<()> {
    if q.trim().is_empty() {
        let chat = ui.get_active_chat();
        if chat.is_empty() {
            return Ok(());
        }
        return conversation(ui, db, &chat, None, ctx);
    }
    ui.set_page("Mensajes".into());
    let rows = db.search(q)?;
    let label = match rows.len() {
        0 => "Sin coincidencias".to_owned(),
        250 => "Primeros 250 resultados · Selecciona un mensaje para abrir el chat".to_owned(),
        n => format!("{n} resultados · Selecciona un mensaje para abrir el chat"),
    };
    ui.set_info(label.into());
    ui.set_searching(true);
    ui.set_selected(-1);
    show_messages(ui, db, rows, ctx);
    ui.invoke_reveal(0);
    Ok(())
}

fn show_watches(ui: &ChatWindow, db: &Store, ctx: &Ctx) {
    use std::collections::HashMap;
    let query = ui.get_watch_query().to_lowercase();
    let from = ui.get_from_date();
    let to = ui.get_to_date();
    let filtered: Vec<_> = db
        .watches
        .iter()
        .filter(|(date, url)| {
            (query.is_empty()
                || url.to_lowercase().contains(&query)
                || store::video_id(url).contains(&query))
                && (from.is_empty() || date.as_str() >= from.as_str())
                && (to.is_empty() || date.get(..10).unwrap_or(date.as_str()) <= to.as_str())
        })
        .collect();
    let mut counts = HashMap::new();
    for (_, url) in &filtered {
        *counts.entry(url.as_str()).or_insert(0usize) += 1;
    }
    let mut first_last: HashMap<&str, (String, String)> = HashMap::new();
    for (date, url) in &filtered {
        let entry = first_last.entry(url.as_str()).or_insert_with(|| {
            (date.clone(), date.clone())
        });
        if date < &entry.0 {
            entry.0 = date.clone();
        }
        if date > &entry.1 {
            entry.1 = date.clone();
        }
    }
    let mut seen = std::collections::HashSet::new();
    let mut rows: Vec<_> = filtered
        .into_iter()
        .filter(|(_, url)| !ui.get_unique() || seen.insert(url.clone()))
        .map(|(date, url)| {
            let id = store::video_id(url);
            let count = counts.get(url.as_str()).copied().unwrap_or(1);
            let (first, last) = first_last
                .get(url.as_str())
                .cloned()
                .unwrap_or((date.clone(), date.clone()));
            Watch {
                date: date.clone().into(),
                label: format!(
                    "▷  Video {}{}",
                    if id.is_empty() { url.as_str() } else { id.as_str() },
                    if count > 1 {
                        format!("  ·  {count} reproducciones")
                    } else {
                        String::new()
                    }
                )
                .into(),
                url: url.clone().into(),
                vid: id.into(),
                count: count as i32,
                first: first.into(),
                last: last.into(),
            }
        })
        .collect();
    if ui.get_ascending() {
        rows.reverse();
    }
    *ctx.playlist.borrow_mut() = rows.iter().map(|r| r.url.to_string()).collect();
    ui.set_watches(model(rows));
}

fn show_records(ui: &ChatWindow, db: &Store, ctx: &Ctx) {
    let page = ui.get_page();
    let rows: Vec<(String, String, String)> = if page.as_str() == "Videos compartidos" {
        db.shared_videos()
            .unwrap_or_default()
            .into_iter()
            .map(|m| (m.date, format!("{} · {}", m.chat, m.sender), m.body))
            .collect()
    } else if page.as_str() == "Línea de tiempo" {
        let mut all: Vec<(String, String, String)> = db
            .sections
            .iter()
            .filter(|(name, _)| *name != "Perfil y privacidad")
            .flat_map(|(name, rs)| {
                rs.iter().map(move |(date, title, url)| {
                    (date.clone(), format!("{name} · {title}"), url.clone())
                })
            })
            .collect();
        all.extend(
            db.watches
                .iter()
                .map(|(date, url)| (date.clone(), "Reproducción".into(), url.clone())),
        );
        if let Ok(chats) = db.chats() {
            for (name, _) in chats {
                if let Ok(messages) = db.conversation(&name) {
                    all.extend(messages.into_iter().map(|m| {
                        (
                            m.date,
                            format!("Mensaje · {} · {}", m.sender, m.body),
                            String::new(),
                        )
                    }))
                }
            }
        }
        all.sort_by(|a, b| b.0.cmp(&a.0));
        all
    } else {
        db.sections.get(page.as_str()).cloned().unwrap_or_default()
    };
    let q = ui.get_records_query().to_lowercase();
    let kind = ui.get_records_kind().to_lowercase();
    let from = ui.get_records_from();
    let to = ui.get_records_to();
    let mut result: Vec<_> = rows
        .into_iter()
        .filter(|(date, label, url)| {
            (q.is_empty() || format!("{label} {url} {date}").to_lowercase().contains(&q))
                && (kind.is_empty() || label.to_lowercase().contains(&kind))
                && (from.is_empty() || date.as_str() >= from.as_str())
                && (to.is_empty() || date.get(..10).unwrap_or(date.as_str()) <= to.as_str())
        })
        .collect();
    if ui.get_records_ascending() {
        result.reverse()
    }
    *ctx.playlist.borrow_mut() = result
        .iter()
        .filter(|(_, _, url)| !url.is_empty())
        .map(|(_, _, url)| url.clone())
        .collect();
    ui.set_records(model(
        result
            .into_iter()
            .map(|(date, label, url)| Watch {
                vid: store::video_id(&url).into(),
                date: date.into(),
                label: label.into(),
                url: url.into(),
                count: 1,
                first: String::new().into(),
                last: String::new().into(),
            })
            .collect(),
    ));
}

fn bars_from(pairs: &[(String, usize)]) -> Vec<Bar> {
    let max = pairs.iter().map(|(_, c)| *c).max().unwrap_or(1).max(1) as f32;
    pairs
        .iter()
        .map(|(label, count)| Bar {
            label: label.clone().into(),
            value: count.to_string().into(),
            frac: *count as f32 / max,
        })
        .collect()
}

fn show_stats(ui: &ChatWindow, db: &Store) {
    let s = stats::compute(db);
    let summary = vec![
        Stat { label: "Reproducciones totales".into(), value: s.total_plays.to_string().into() },
        Stat { label: "Videos únicos".into(), value: s.unique_videos.to_string().into() },
        Stat { label: "Mensajes totales".into(), value: s.total_messages.to_string().into() },
        Stat { label: "Conversaciones".into(), value: s.conversations.to_string().into() },
        Stat { label: "Mensajes enviados".into(), value: s.sent.to_string().into() },
        Stat { label: "Mensajes recibidos".into(), value: s.received.to_string().into() },
        Stat { label: "Actividad externa".into(), value: s.external_count.to_string().into() },
        Stat {
            label: "Primer registro".into(),
            value: if s.first_record.is_empty() { "—".into() } else { s.first_record.clone().into() },
        },
        Stat {
            label: "Último registro".into(),
            value: if s.last_record.is_empty() { "—".into() } else { s.last_record.clone().into() },
        },
    ];
    ui.set_stats_summary(model(summary));
    ui.set_stats_month(model(bars_from(&s.by_month)));
    let hours: Vec<(String, usize)> = s
        .by_hour
        .iter()
        .enumerate()
        .map(|(h, c)| (format!("{h:02}:00"), *c))
        .collect();
    ui.set_stats_hour(model(bars_from(&hours)));
    let days = ["Dom", "Lun", "Mar", "Mié", "Jue", "Vie", "Sáb"];
    let weekdays: Vec<(String, usize)> = s
        .by_weekday
        .iter()
        .enumerate()
        .map(|(d, c)| (days[d].to_string(), *c))
        .collect();
    ui.set_stats_weekday(model(bars_from(&weekdays)));
    ui.set_stats_videos(model(
        s.top_videos
            .iter()
            .map(|(id, c)| Stat { label: format!("Video {id}").into(), value: c.to_string().into() })
            .collect(),
    ));
    ui.set_stats_chats(model(
        s.top_chats
            .iter()
            .map(|(name, c)| Stat { label: name.clone().into(), value: c.to_string().into() })
            .collect(),
    ));
    ui.set_stats_searches(model(
        s.top_searches
            .iter()
            .map(|(term, c)| Stat { label: term.clone().into(), value: c.to_string().into() })
            .collect(),
    ));
    ui.set_stats_kinds(model(
        s.by_kind
            .iter()
            .map(|(kind, c)| Stat { label: kind.clone().into(), value: c.to_string().into() })
            .collect(),
    ));
}

fn escape_pointer(s: &str) -> String {
    s.replace('~', "~0").replace('/', "~1")
}

fn build_tree(state: &TreeState) -> Vec<TreeNode> {
    let mut out = Vec::new();
    fn walk(
        value: &serde_json::Value,
        path: &str,
        label: &str,
        depth: i32,
        expanded: &HashSet<String>,
        out: &mut Vec<TreeNode>,
    ) {
        let (kind, value_str, is_container) = match value {
            serde_json::Value::Object(map) => ("object", format!("{} claves", map.len()), true),
            serde_json::Value::Array(arr) => ("array", format!("{} elementos", arr.len()), true),
            serde_json::Value::String(s) => ("string", s.clone(), false),
            serde_json::Value::Number(n) => ("number", n.to_string(), false),
            serde_json::Value::Bool(b) => ("bool", b.to_string(), false),
            serde_json::Value::Null => ("null", "null".to_string(), false),
        };
        let is_expanded = expanded.contains(path);
        out.push(TreeNode {
            path: path.to_string().into(),
            label: label.to_string().into(),
            kind: kind.into(),
            depth,
            expanded: is_expanded,
            value: value_str.into(),
        });
        if is_container && is_expanded {
            match value {
                serde_json::Value::Object(map) => {
                    for (k, v) in map {
                        walk(
                            v,
                            &format!("{path}/{}", escape_pointer(k)),
                            k,
                            depth + 1,
                            expanded,
                            out,
                        );
                    }
                }
                serde_json::Value::Array(arr) => {
                    for (i, v) in arr.iter().enumerate() {
                        walk(v, &format!("{path}/{i}"), &format!("[{i}]"), depth + 1, expanded, out);
                    }
                }
                _ => {}
            }
        }
    }
    walk(&state.root, "", "Raíz", 0, &state.expanded, &mut out);
    out
}

fn show_tree(ui: &ChatWindow, tree: &TreeStateRef) {
    let state = tree.borrow();
    ui.set_tree(model(build_tree(&state)));
    let detail = if state.selected.is_empty() {
        "Selecciona un elemento para ver su detalle.".to_string()
    } else {
        match state.root.pointer(&state.selected) {
            Some(v) => serde_json::to_string_pretty(v).unwrap_or_else(|_| format!("{v}")),
            None => "Elemento no encontrado.".to_string(),
        }
    };
    ui.set_tree_detail(detail.into());
}

fn show_chat_stats(ui: &ChatWindow, db: &Store, chat: &str) {
    let cs = stats::chat_stats(db, chat);
    let mut summary = vec![
        Stat { label: "Mensajes".into(), value: cs.total.to_string().into() },
        Stat { label: "Primera interacción".into(), value: if cs.first.is_empty() { "—".into() } else { cs.first.clone().into() } },
        Stat { label: "Última interacción".into(), value: if cs.last.is_empty() { "—".into() } else { cs.last.clone().into() } },
        Stat { label: "Stickers".into(), value: cs.stickers.to_string().into() },
        Stat { label: "Videos compartidos".into(), value: cs.videos.to_string().into() },
        Stat { label: "Enlaces".into(), value: cs.links.to_string().into() },
    ];
    for (name, count, pct) in &cs.participants {
        summary.push(Stat {
            label: format!("{name} ({pct:.1}%)").into(),
            value: count.to_string().into(),
        });
    }
    for (emoji, count) in &cs.top_emojis {
        summary.push(Stat { label: format!("Emoji {emoji}").into(), value: count.to_string().into() });
    }
    for (word, count) in &cs.top_words {
        summary.push(Stat { label: format!("“{word}”").into(), value: count.to_string().into() });
    }
    ui.set_chat_stats(model(summary));
    let hours: Vec<(String, usize)> = cs
        .by_hour
        .iter()
        .enumerate()
        .map(|(h, c)| (format!("{h:02}:00"), *c))
        .collect();
    ui.set_chat_hours(model(bars_from(&hours)));
}

fn load_store(ui: &ChatWindow, ctx: &Ctx, store: Store, path: &Path) {
    ui.set_account_path(path.to_string_lossy().to_string().into());
    let chats = store.chats().unwrap_or_default();
    let total: i32 = chats.iter().map(|c| c.1).sum();
    ui.set_account(format!("@{}", store.owner).into());
    ui.set_summary(
        format!(
            "{} reproducciones  ·  {} videos únicos\n{} mensajes  ·  {} conversaciones\n{} Me gusta  ·  {} favoritos  ·  {} búsquedas",
            store.counts[0], store.counts[1], total, chats.len(), store.counts[2], store.counts[3], store.counts[4]
        )
        .into(),
    );
    let mut months = std::collections::BTreeMap::new();
    for (date, _) in &store.watches {
        if let Some(month) = date.get(..7) {
            *months.entry(month.to_string()).or_insert(0usize) += 1;
        }
    }
    let max_month = months.values().copied().max().unwrap_or(1);
    let activity = months
        .iter()
        .rev()
        .take(12)
        .rev()
        .map(|(month, count)| {
            format!(
                "{}   {}  {}",
                month,
                "▮".repeat((count * 18 / max_month).max(1)),
                count
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let recent = chats
        .iter()
        .take(3)
        .map(|(name, count)| format!("{}  ·  {} mensajes", name, count))
        .collect::<Vec<_>>()
        .join("\n");
    ui.set_activity(activity.into());
    ui.set_recent(recent.into());
    ui.set_contacts(model(
        chats
            .iter()
            .map(|(name, total)| Contact {
                name: name.clone().into(),
                total: *total,
            })
            .collect(),
    ));
    ui.set_notice("".into());
    show_stats(ui, &store);
    {
        let mut tree = ctx.tree.borrow_mut();
        tree.root = store.original.clone();
        tree.expanded.clear();
        tree.selected.clear();
    }
    show_tree(ui, &ctx.tree);
    show_watches(ui, &store, ctx);
    let first = chats.first().map(|c| c.0.clone()).unwrap_or_default();
    *ctx.state.borrow_mut() = store;
    if !first.is_empty() {
        let db = ctx.state.borrow();
        let _ = conversation(ui, &db, &first, None, ctx);
    }
    ui.set_page("Resumen".into());
}

fn finish_import(ui: &ChatWindow, ctx: &Ctx, store: Store, path: &Path) {
    let owner = store.owner.clone();
    let display = if owner.is_empty() {
        "Cuenta".to_string()
    } else {
        format!("@{owner}")
    };
    let msg = {
        let mut reg = ctx.registry.borrow_mut();
        let (_, msg) = accounts::register(&mut reg, path, &owner, &display);
        let _ = accounts::save_registry(&reg);
        msg
    };
    load_store(ui, ctx, store, path);
    refresh_accounts(ui, ctx);
    ui.set_notice(msg.into());
}

fn start_import(ui: &ChatWindow, ctx: &Ctx, path: PathBuf) {
    let (tx, rx) = mpsc::channel();
    import::spawn_import(path.clone(), tx);
    {
        let mut bg = ctx.bg.borrow_mut();
        bg.import_rx = Some(rx);
        bg.import_path = Some(path);
    }
    ui.set_importing(true);
    ui.set_progress("Iniciando importación…".into());
}

fn apply_sticker(
    ctx: &Ctx,
    url: &str,
    path: &str,
) {
    let keys = ctx
        .pending_stickers
        .borrow_mut()
        .remove(url)
        .unwrap_or_default();
    if keys.is_empty() {
        return;
    }
    let Some(model) = ctx.messages_model.borrow().clone() else {
        return;
    };
    let rows: Vec<Message> = model.iter().collect();
    for (idx, msg) in rows.iter().enumerate() {
        if keys.contains(&msg.key) {
            let mut updated = msg.clone();
            if let Ok(img) = slint::Image::load_from_path(std::path::Path::new(&path)) {
                updated.image = img;
                updated.has_image = true;
                model.set_row_data(idx, updated);
            }
        }
    }
}

fn poll_background(ui: &ChatWindow, ctx: &Ctx) {
    let import_events: Vec<import::ImportEvent> = {
        let bg = ctx.bg.borrow();
        let mut events = Vec::new();
        if let Some(rx) = bg.import_rx.as_ref() {
            while let Ok(ev) = rx.try_recv() {
                events.push(ev);
            }
        }
        events
    };
    for ev in import_events {
        match ev {
            import::ImportEvent::Progress(msg) => ui.set_progress(msg.into()),
            import::ImportEvent::Done(result) => {
                let path = ctx.bg.borrow_mut().import_path.take();
                ctx.bg.borrow_mut().import_rx = None;
                ui.set_importing(false);
                match result {
                    Ok(store) => {
                        if let Some(p) = path {
                            finish_import(ui, ctx, store, &p);
                        } else {
                            load_store(ui, ctx, store, Path::new(""));
                        }
                    }
                    Err(e) => {
                        ui.set_notice(format!("Error de importación: {e}").into());
                        ui.set_page("Resumen".into());
                    }
                }
            }
        }
    }
    let sticker_events: Vec<stickers::StickerReady> = {
        let bg = ctx.bg.borrow();
        let mut events = Vec::new();
        if let Some(rx) = bg.sticker_rx.as_ref() {
            while let Ok(ev) = rx.try_recv() {
                events.push(ev);
            }
        }
        events
    };
    for ev in sticker_events {
        apply_sticker(ctx, &ev.url, &ev.path);
    }
}

fn refresh_accounts(ui: &ChatWindow, ctx: &Ctx) {
    let reg = ctx.registry.borrow();
    let active_path = ui.get_account_path();
    let rows = reg
        .accounts
        .iter()
        .map(|a| {
            let missing = accounts::is_missing(a);
            let file_name = Path::new(&a.path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            Account {
                id: a.id.clone().into(),
                path: a.path.clone().into(),
                name: a.name.clone().into(),
                summary: format!("{} · {}", file_name, a.path).into(),
                missing,
            }
        })
        .collect();
    drop(reg);
    let _ = active_path;
    ui.set_accounts(model(rows));
}

fn play_video(ui: &ChatWindow, ctx: &Ctx, url: &str) {
    if url.is_empty() {
        return;
    }
    let playlist = ctx.playlist.borrow().clone();
    let index = playlist.iter().position(|u| u == url).unwrap_or(0);
    let list = if playlist.is_empty() || !playlist.contains(&url.to_string()) {
        vec![url.to_string()]
    } else {
        playlist
    };
    let idx = if list.len() == 1 { 0 } else { index };
    player::open(ui, &ctx.player, list, idx);
}

fn report(ui: &ChatWindow, result: Result<()>) {
    if let Err(e) = result {
        ui.set_notice(format!("No se pudo completar la operación. {e}").into())
    }
}

fn adjacent_json() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    let dir = exe.parent()?;
    let paths: Vec<_> = dir
        .read_dir()
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .is_some_and(|x| x.eq_ignore_ascii_case("json"))
        })
        .collect();
    if paths.len() == 1 {
        return paths.into_iter().next();
    }
    paths.into_iter().find(|p| {
        p.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("user_data_tiktok.json"))
    })
}

fn main() -> Result<()> {
    let ui = ChatWindow::new()?;
    let ctx = Ctx {
        state: Rc::new(RefCell::new(Store::empty()?)),
        registry: Rc::new(RefCell::new(accounts::load_registry())),
        player: player::new_player(),
        messages_model: Rc::new(RefCell::new(None)),
        pending_stickers: Rc::new(RefCell::new(HashMap::new())),
        playlist: Rc::new(RefCell::new(Vec::new())),
        tree: Rc::new(RefCell::new(TreeState {
            root: serde_json::Value::Null,
            expanded: HashSet::new(),
            selected: String::new(),
        })),
        bg: Rc::new(RefCell::new(Background {
            import_rx: None,
            import_path: None,
            sticker_rx: None,
        })),
    };
    ui.set_dark(ctx.registry.borrow().dark);
    ui.set_persist_accounts(true);

    // Temporizador de fondo: progreso de importación y descarga de stickers.
    let ctx_timer = ctx.clone();
    let w_timer = ui.as_weak();
    let mut bg_timer = slint::Timer::default();
    bg_timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(50),
        move || {
            if let Some(ui) = w_timer.upgrade() {
                poll_background(&ui, &ctx_timer);
            }
        },
    );

    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_filter_watch(move || {
        if let Some(ui) = w.upgrade() {
            let db = c.state.borrow();
            show_watches(&ui, &db, &c);
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_filter_records(move || {
        if let Some(ui) = w.upgrade() {
            let db = c.state.borrow();
            show_records(&ui, &db, &c);
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_navigate(move |page| {
        if let Some(ui) = w.upgrade() {
            ui.set_page(page.clone());
            ui.set_records_kind("".into());
            ui.set_records_query("".into());
            ui.set_records_from("".into());
            ui.set_records_to("".into());
            ui.set_records_ascending(false);
            let db = c.state.borrow();
            match page.as_str() {
                "Estadísticas" => show_stats(&ui, &db),
                "Explorador JSON" => show_tree(&ui, &c.tree),
                _ => show_records(&ui, &db, &c),
            }
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_select_account(move |path| {
        if let Some(ui) = w.upgrade() {
            let p = PathBuf::from(path.as_str());
            if p.exists() {
                let found_id = c
                    .registry
                    .borrow()
                    .accounts
                    .iter()
                    .find(|a| a.path == path.as_str())
                    .map(|a| a.id.clone());
                if let Some(id) = found_id {
                    let mut reg = c.registry.borrow_mut();
                    accounts::set_active(&mut reg, &id);
                    let _ = accounts::save_registry(&reg);
                }
                start_import(&ui, &c, p);
            } else {
                ui.set_notice("El archivo de esta cuenta no se encontró. Usa «Reubicar».".into());
            }
            refresh_accounts(&ui, &c);
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_remove_account(move |id| {
        if let Some(ui) = w.upgrade() {
            let removed_path = {
                let mut reg = c.registry.borrow_mut();
                let path = reg
                    .accounts
                    .iter()
                    .find(|a| a.id == id.as_str())
                    .map(|a| a.path.clone());
                accounts::remove(&mut reg, id.as_str());
                let _ = accounts::save_registry(&reg);
                path
            };
            if let Some(path) = removed_path {
                if ui.get_account_path() == path.as_str() {
                    let next = c
                        .registry
                        .borrow()
                        .accounts
                        .iter()
                        .find(|a| !accounts::is_missing(a))
                        .map(|a| a.path.clone());
                    if let Some(p) = next {
                        start_import(&ui, &c, PathBuf::from(p));
                    } else if let Ok(empty) = Store::empty() {
                        *c.state.borrow_mut() = empty;
                        ui.set_account_path("".into());
                        ui.set_account("".into());
                        ui.set_summary("".into());
                        ui.set_contacts(model(Vec::new()));
                        ui.set_messages(model(Vec::new()));
                        ui.set_watches(model(Vec::new()));
                    }
                }
            }
            refresh_accounts(&ui, &c);
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_rename_account(move |id, name| {
        if let Some(_ui) = w.upgrade() {
            let mut reg = c.registry.borrow_mut();
            accounts::rename(&mut reg, id.as_str(), name.as_str());
            let _ = accounts::save_registry(&reg);
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_relocate_account(move |id| {
        if let Some(ui) = w.upgrade() {
            let recovered = c
                .registry
                .borrow()
                .accounts
                .iter()
                .find(|a| a.id == id.as_str())
                .and_then(accounts::recover_path);
            if let Some(p) = recovered {
                let mut reg = c.registry.borrow_mut();
                accounts::relocate(&mut reg, id.as_str(), &p);
                let _ = accounts::save_registry(&reg);
                drop(reg);
                refresh_accounts(&ui, &c);
                ui.set_notice("Ruta recuperada.".into());
            } else if let Some(p) = rfd::FileDialog::new()
                .add_filter("Exportación de TikTok", &["json", "zip"])
                .pick_file()
            {
                let mut reg = c.registry.borrow_mut();
                accounts::relocate(&mut reg, id.as_str(), &p);
                let _ = accounts::save_registry(&reg);
                drop(reg);
                refresh_accounts(&ui, &c);
                ui.set_notice("Ruta actualizada.".into());
            }
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_toggle_persistence(move || {
        if let Some(ui) = w.upgrade() {
            let enabled = !ui.get_persist_accounts();
            ui.set_persist_accounts(enabled);
            if !enabled {
                let mut reg = c.registry.borrow_mut();
                reg.accounts.clear();
                reg.active_id.clear();
                let _ = accounts::save_registry(&reg);
            }
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_browse(move || {
        let picked = rfd::FileDialog::new()
            .set_title("Selecciona tu exportación de TikTok (JSON o ZIP)")
            .add_filter("Exportación de TikTok", &["json", "zip"])
            .add_filter("Todos los archivos", &["*"])
            .pick_file();
        let Some(ui) = w.upgrade() else { return };
        match picked {
            Some(path) => start_import(&ui, &c, path),
            None => {
                if ui.get_notice().is_empty() {
                    ui.set_notice(
                        "Si el selector no aparece, escribe la ruta completa del JSON o ZIP y pulsa «Abrir ruta»."
                            .into(),
                    );
                }
            }
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_open_path(move |path| {
        if let Some(ui) = w.upgrade() {
            let p = PathBuf::from(path.trim().trim_matches('"'));
            if p.is_file() {
                start_import(&ui, &c, p);
            } else {
                ui.set_notice("La ruta indicada no corresponde a un archivo existente.".into());
            }
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_choose(move |name| {
        if let Some(ui) = w.upgrade() {
            let db = c.state.borrow();
            report(&ui, conversation(&ui, &db, name.as_str(), None, &c));
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_search(move |q| {
        if let Some(ui) = w.upgrade() {
            let db = c.state.borrow();
            report(&ui, search(&ui, &db, q.as_str(), &c));
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_jump(move |name, id| {
        if let Some(ui) = w.upgrade() {
            let db = c.state.borrow();
            report(&ui, conversation(&ui, &db, name.as_str(), Some(id), &c));
        }
    });
    let w = ui.as_weak();
    ui.on_open_link(move |url| {
        if url.starts_with("https://") || url.starts_with("http://") {
            if let Some(ui) = w.upgrade() {
                report(&ui, open::that(url.as_str()).map_err(Into::into))
            }
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_play_video(move |url| {
        if let Some(ui) = w.upgrade() {
            play_video(&ui, &c, url.as_str());
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_export_records(move |format| {
        if let Some(ui) = w.upgrade() {
            let page = ui.get_page().to_string();
            let db = c.state.borrow();
            let ext = if format.as_str() == "json" { "json" } else { "csv" };
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(format!("visok_{page}.{ext}"))
                .save_file()
            {
                let result = if ext == "json" {
                    exporter::export_records_json(&db, &page, &path)
                } else {
                    exporter::export_records_csv(&db, &page, &path)
                };
                match result {
                    Ok(()) => ui.set_notice("Exportación completada.".into()),
                    Err(e) => ui.set_notice(format!("No se pudo exportar: {e}").into()),
                }
            }
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_export_chat(move |format| {
        if let Some(ui) = w.upgrade() {
            let chat = ui.get_active_chat().to_string();
            if chat.is_empty() {
                return;
            }
            let db = c.state.borrow();
            let ext = format.as_str();
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(format!("conversacion.{ext}"))
                .save_file()
            {
                match exporter::export_chat(&db, &chat, ext, &path) {
                    Ok(()) => ui.set_notice("Conversación exportada.".into()),
                    Err(e) => ui.set_notice(format!("No se pudo exportar: {e}").into()),
                }
            }
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_export_watches(move |format| {
        if let Some(ui) = w.upgrade() {
            let db = c.state.borrow();
            let ext = if format.as_str() == "json" { "json" } else { "csv" };
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(format!("historial.{ext}"))
                .save_file()
            {
                let result = if ext == "json" {
                    exporter::export_watches_json(&db, &path)
                } else {
                    exporter::export_watches_csv(&db, &path)
                };
                match result {
                    Ok(()) => ui.set_notice("Historial exportado.".into()),
                    Err(e) => ui.set_notice(format!("No se pudo exportar: {e}").into()),
                }
            }
        }
    });
    let w = ui.as_weak();
    ui.on_copy_text(move |text| {
        if let Some(ui) = w.upgrade() {
            match arboard::Clipboard::new().and_then(|mut cb| cb.set_text(text.to_string())) {
                Ok(()) => ui.set_notice("Copiado al portapapeles.".into()),
                Err(e) => ui.set_notice(format!("No se pudo copiar: {e}").into()),
            }
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_tree_toggle(move |path| {
        if let Some(ui) = w.upgrade() {
            let mut tree = c.tree.borrow_mut();
            if tree.expanded.contains(path.as_str()) {
                tree.expanded.remove(path.as_str());
            } else {
                tree.expanded.insert(path.to_string());
            }
            drop(tree);
            show_tree(&ui, &c.tree);
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_tree_select(move |path| {
        if let Some(ui) = w.upgrade() {
            c.tree.borrow_mut().selected = path.to_string();
            show_tree(&ui, &c.tree);
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_toggle_theme(move || {
        if let Some(ui) = w.upgrade() {
            let dark = !ui.get_dark();
            ui.set_dark(dark);
            let mut reg = c.registry.borrow_mut();
            reg.dark = dark;
            let _ = accounts::save_registry(&reg);
        }
    });
    let c = ctx.clone();
    let w = ui.as_weak();
    ui.on_toggle_chat_stats(move || {
        if let Some(ui) = w.upgrade() {
            let show = !ui.get_show_chat_stats();
            ui.set_show_chat_stats(show);
            if show {
                let chat = ui.get_active_chat().to_string();
                if !chat.is_empty() {
                    let db = c.state.borrow();
                    show_chat_stats(&ui, &db, &chat);
                }
            }
        }
    });

    // Carga inicial: argumento, JSON junto al ejecutable o última cuenta.
    let mut args = env::args_os().skip(1);
    let initial = args.next().map(PathBuf::from).or_else(adjacent_json);
    if let Some(path) = initial {
        if path.exists() {
            match Store::load(&path) {
                Ok(store) => finish_import(&ui, &ctx, store, &path),
                Err(e) => report(&ui, Err(e)),
            }
        }
    } else {
        let active = ctx
            .registry
            .borrow()
            .accounts
            .iter()
            .find(|a| a.id == ctx.registry.borrow().active_id)
            .map(|a| a.path.clone());
        if let Some(path) = active {
            let p = PathBuf::from(&path);
            if p.exists() {
                match Store::load(&p) {
                    Ok(store) => load_store(&ui, &ctx, store, &p),
                    Err(_) => {}
                }
            }
        }
    }
    refresh_accounts(&ui, &ctx);
    ui.show()?;
    if args.next().as_deref() == Some(std::ffi::OsStr::new("--measure")) {
        let output = PathBuf::from(args.next().ok_or("Falta la ruta del informe")?);
        let w = ui.as_weak();
        let state = ctx.state.clone();
        slint::Timer::single_shot(std::time::Duration::from_secs(4), move || {
            if let Some(ui) = w.upgrade() {
                let result = measure::run(&ui, &state.borrow())
                    .unwrap_or_else(|e| serde_json::json!({"error":e.to_string()}));
                if let Err(e) = std::fs::write(output, result.to_string()) {
                    eprintln!("{e}")
                }
            }
            let _ = slint::quit_event_loop();
        });
    }
    ui.run()?;
    Ok(())
}

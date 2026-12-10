#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod measure;
mod store;
mod ui;

use slint::{ComponentHandle, ModelRc, VecModel};
use std::{
    cell::RefCell,
    env,
    error::Error,
    path::{Path, PathBuf},
    rc::Rc,
};
use store::{Entry, Store};
use ui::{Account, ChatWindow, Contact, Message, Watch};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type State = Rc<RefCell<Store>>;

fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    Rc::new(VecModel::from(rows)).into()
}

fn show_messages(ui: &ChatWindow, db: &Store, rows: Vec<Entry>) {
    let messages = rows
        .into_iter()
        .map(|m| {
            let link = m
                .body
                .split_whitespace()
                .find(|s| s.starts_with("https://") || s.starts_with("http://"))
                .unwrap_or("")
                .trim_end_matches([')', ']', '.', ',']);
            Message {
                key: m.id,
                chat: m.chat.into(),
                mine: !db.owner.is_empty()
                    && m.sender
                        .trim_start_matches('@')
                        .eq_ignore_ascii_case(&db.owner),
                sender: m.sender.into(),
                stamp: m.date.into(),
                link: link.into(),
                body: m.body.into(),
            }
        })
        .collect();
    ui.set_messages(model(messages));
}

fn conversation(ui: &ChatWindow, db: &Store, name: &str, target: Option<i32>) -> Result<()> {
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
    show_messages(ui, db, rows);
    ui.invoke_reveal(index as i32);
    Ok(())
}

fn search(ui: &ChatWindow, db: &Store, q: &str) -> Result<()> {
    if q.trim().is_empty() {
        return conversation(ui, db, &ui.get_active_chat(), None);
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
    show_messages(ui, db, rows);
    ui.invoke_reveal(0);
    Ok(())
}

fn show_watches(ui: &ChatWindow, db: &Store) {
    use std::collections::HashMap;
    let query = ui.get_watch_query().to_lowercase();
    let from = ui.get_from_date();
    let to = ui.get_to_date();
    let filtered: Vec<_> = db
        .watches
        .iter()
        .filter(|(date, url)| {
            url.to_lowercase().contains(&query)
                && (from.is_empty() || date.as_str() >= from.as_str())
                && (to.is_empty() || date.get(..10).unwrap_or(date.as_str()) <= to.as_str())
        })
        .collect();
    let mut counts = HashMap::new();
    for (_, url) in &filtered {
        *counts.entry(url.as_str()).or_insert(0usize) += 1;
    }
    let mut seen = std::collections::HashSet::new();
    let mut rows: Vec<_> = filtered
        .into_iter()
        .filter(|(_, url)| !ui.get_unique() || seen.insert(url.clone()))
        .map(|(date, url)| {
            let id = url
                .split('/')
                .filter(|x| !x.is_empty())
                .last()
                .unwrap_or("");
            let count = counts.get(url.as_str()).copied().unwrap_or(1);
            Watch {
                date: date.clone().into(),
                label: format!(
                    "▷  Video {}{}",
                    id,
                    if count > 1 {
                        format!("  ·  {count} reproducciones")
                    } else {
                        String::new()
                    }
                )
                .into(),
                url: url.clone().into(),
            }
        })
        .collect();
    if ui.get_ascending() {
        rows.reverse();
    }
    ui.set_watches(model(rows));
}

fn show_records(ui: &ChatWindow, db: &Store) {
    let page = ui.get_page();
    let mut rows = db.sections.get(page.as_str()).cloned().unwrap_or_default();
    if page == "Línea de tiempo" {
        rows = db
            .sections
            .iter()
            .filter(|(name, _)| *name != "Perfil y privacidad")
            .flat_map(|(name, rs)| {
                rs.iter().map(move |(date, title, url)| {
                    (date.clone(), format!("{name} · {title}"), url.clone())
                })
            })
            .collect();
        rows.extend(
            db.watches
                .iter()
                .map(|(date, url)| (date.clone(), "Reproducción".into(), url.clone())),
        );
        if let Ok(chats) = db.chats() {
            for (name, _) in chats {
                if let Ok(messages) = db.conversation(&name) {
                    rows.extend(messages.into_iter().map(|m| {
                        (
                            m.date,
                            format!("Mensaje · {} · {}", m.sender, m.body),
                            String::new(),
                        )
                    }))
                }
            }
        }
        rows.sort_by(|a, b| b.0.cmp(&a.0));
    } else if page == "Estadísticas" {
        rows = db
            .sections
            .iter()
            .map(|(name, rows)| {
                (
                    String::new(),
                    format!("{name} · {} registros", rows.len()),
                    String::new(),
                )
            })
            .collect();
        rows.push((
            String::new(),
            format!("Reproducciones · {}", db.counts[0]),
            String::new(),
        ));
        rows.push((
            String::new(),
            format!("Videos únicos · {}", db.counts[1]),
            String::new(),
        ));
    } else if page == "Explorador JSON" {
        fn walk(v: &serde_json::Value, path: &str, out: &mut Vec<(String, String, String)>) {
            match v {
                serde_json::Value::Object(map) => {
                    for (k, value) in map {
                        walk(value, &format!("{path} / {k}"), out)
                    }
                }
                serde_json::Value::Array(values) => {
                    out.push((
                        String::new(),
                        format!("{path} · {} elementos", values.len()),
                        String::new(),
                    ));
                    for (i, value) in values.iter().enumerate() {
                        walk(value, &format!("{path} / {i}"), out)
                    }
                }
                _ => out.push((String::new(), format!("{path} · {v}"), String::new())),
            }
        }
        walk(&db.original, "Raíz", &mut rows);
    }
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
    ui.set_records(model(
        result
            .into_iter()
            .map(|(date, label, url)| Watch {
                date: date.into(),
                label: label.into(),
                url: url.into(),
            })
            .collect(),
    ));
}
fn load(ui: &ChatWindow, state: &State, path: &Path) -> Result<()> {
    let db = Store::load(path)?;
    let chats = db.chats()?;
    let total: i32 = chats.iter().map(|c| c.1).sum();
    ui.set_account(format!("@{}", db.owner).into());
    ui.set_summary(format!("{} reproducciones  ·  {} videos únicos\n{} mensajes  ·  {} conversaciones\n{} Me gusta  ·  {} favoritos  ·  {} búsquedas",db.counts[0],db.counts[1],total,chats.len(),db.counts[2],db.counts[3],db.counts[4]).into());
    show_watches(ui, &db);
    let mut months = std::collections::BTreeMap::new();
    for (date, _) in &db.watches {
        if let Some(month) = date.get(..7) {
            *months.entry(month.to_string()).or_insert(0usize) += 1;
        }
    }
    let activity = months
        .iter()
        .rev()
        .take(12)
        .rev()
        .map(|(month, count)| {
            format!(
                "{}   {}  {}",
                month,
                "▮".repeat((count * 18 / months.values().copied().max().unwrap_or(1)).max(1)),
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
    let first = chats.first().map(|c| c.0.clone()).unwrap_or_default();
    ui.set_contacts(model(
        chats
            .into_iter()
            .map(|(name, total)| Contact {
                name: name.into(),
                total,
            })
            .collect(),
    ));
    ui.set_notice("".into());
    conversation(ui, &db, &first, None)?;
    if first.is_empty() {
        ui.set_info("Este JSON no contiene conversaciones.".into())
    }
    ui.set_page("Resumen".into());
    ui.set_account_path(path.to_string_lossy().to_string().into());
    *state.borrow_mut() = db;
    Ok(())
}

fn registry_path() -> Result<PathBuf> {
    Ok(env::current_exe()?
        .parent()
        .ok_or("No se encontró la carpeta de la aplicación")?
        .join("visor-cuentas.json"))
}
fn save_registry(
    accounts: &[(PathBuf, String, String)],
    active: &str,
    enabled: bool,
) -> Result<()> {
    let path = registry_path()?;
    if enabled {
        let paths: Vec<_> = accounts
            .iter()
            .map(|(p, _, _)| p.to_string_lossy().to_string())
            .collect();
        let data = serde_json::json!({"version":1,"paths":paths,"active":active});
        let temp = path.with_extension("tmp");
        std::fs::write(&temp, serde_json::to_vec(&data)?)?;
        std::fs::rename(temp, path)?;
    } else if path.exists() {
        std::fs::remove_file(path)?
    }
    Ok(())
}
fn persist_accounts(ui: &ChatWindow, accounts: &[(PathBuf, String, String)]) {
    if ui.get_persist_accounts() {
        report(
            ui,
            save_registry(accounts, ui.get_account_path().as_str(), true),
        )
    }
}
fn refresh_accounts(ui: &ChatWindow, accounts: &[(PathBuf, String, String)]) {
    ui.set_accounts(model(
        accounts
            .iter()
            .map(|(path, name, summary)| Account {
                path: path.to_string_lossy().to_string().into(),
                name: name.clone().into(),
                summary: summary.clone().into(),
            })
            .collect(),
    ));
}
fn register_account(
    ui: &ChatWindow,
    db: &Store,
    accounts: &Rc<RefCell<Vec<(PathBuf, String, String)>>>,
    path: &Path,
) {
    let chats = db.chats().unwrap_or_default();
    let messages: i32 = chats.iter().map(|(_, n)| n).sum();
    let mut list = accounts.borrow_mut();
    if !list.iter().any(|(p, _, _)| p == path) {
        list.push((
            path.to_path_buf(),
            if db.owner.is_empty() {
                "Cuenta".into()
            } else {
                format!("@{}", db.owner)
            },
            format!(
                "{} · {} reproducciones · {} mensajes",
                path.file_name().unwrap_or_default().to_string_lossy(),
                db.counts[0],
                messages
            ),
        ));
    }
    refresh_accounts(ui, &list);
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
    let state = Rc::new(RefCell::new(Store::empty()?));
    let accounts: Rc<RefCell<Vec<(PathBuf, String, String)>>> = Rc::new(RefCell::new(Vec::new()));
    let s = state.clone();
    let w = ui.as_weak();
    ui.on_filter_watch(move || {
        if let Some(ui) = w.upgrade() {
            show_watches(&ui, &s.borrow())
        }
    });
    let w = ui.as_weak();
    let s = state.clone();
    ui.on_filter_records(move || {
        if let Some(ui) = w.upgrade() {
            show_records(&ui, &s.borrow())
        }
    });
    let w = ui.as_weak();
    let s = state.clone();
    ui.on_navigate(move |page| {
        if let Some(ui) = w.upgrade() {
            ui.set_page(page);
            ui.set_records_kind("".into());
            ui.set_records_query("".into());
            ui.set_records_from("".into());
            ui.set_records_to("".into());
            ui.set_records_ascending(false);
            show_records(&ui, &s.borrow());
        }
    });
    let s = state.clone();
    let acc = accounts.clone();
    let w = ui.as_weak();
    ui.on_select_account(move |path| {
        if let Some(ui) = w.upgrade() {
            report(&ui, load(&ui, &s, Path::new(path.as_str())));
            refresh_accounts(&ui, &acc.borrow());
            persist_accounts(&ui, &acc.borrow())
        }
    });
    let s = state.clone();
    let acc = accounts.clone();
    let w = ui.as_weak();
    ui.on_remove_account(move |path| {
        if let Some(ui) = w.upgrade() {
            acc.borrow_mut()
                .retain(|(p, _, _)| p.to_string_lossy() != path.as_str());
            if ui.get_account_path() == path {
                let next = acc.borrow().first().map(|(p, _, _)| p.clone());
                if let Some(p) = next {
                    report(&ui, load(&ui, &s, &p));
                    ui.set_page("Mis cuentas".into())
                } else {
                    if let Ok(empty) = Store::empty() {
                        *s.borrow_mut() = empty
                    }
                    ui.set_account_path("".into());
                    ui.set_account("".into());
                    ui.set_summary("".into());
                    ui.set_contacts(model(Vec::new()));
                    ui.set_messages(model(Vec::new()));
                    ui.set_watches(model(Vec::new()));
                }
            }
            refresh_accounts(&ui, &acc.borrow());
            persist_accounts(&ui, &acc.borrow());
        }
    });
    let s = state.clone();
    let acc = accounts.clone();
    let w = ui.as_weak();
    let toggle_acc = accounts.clone();
    let toggle_w = ui.as_weak();
    ui.on_toggle_persistence(move |enabled| {
        if let Some(ui) = toggle_w.upgrade() {
            match save_registry(
                &toggle_acc.borrow(),
                ui.get_account_path().as_str(),
                enabled,
            ) {
                Ok(()) => ui.set_persist_accounts(enabled),
                Err(e) => report(&ui, Err(e)),
            }
        }
    });
    ui.on_browse(move || {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Exportación de TikTok", &["json"])
            .pick_file()
        {
            if let Some(ui) = w.upgrade() {
                match load(&ui, &s, &path) {
                    Ok(()) => {
                        register_account(&ui, &s.borrow(), &acc, &path);
                        persist_accounts(&ui, &acc.borrow());
                    }
                    Err(e) => report(&ui, Err(e)),
                }
            }
        }
    });
    let s = state.clone();
    let w = ui.as_weak();
    ui.on_choose(move |name| {
        if let Some(ui) = w.upgrade() {
            report(&ui, conversation(&ui, &s.borrow(), &name, None))
        }
    });
    let s = state.clone();
    let w = ui.as_weak();
    ui.on_search(move |q| {
        if let Some(ui) = w.upgrade() {
            report(&ui, search(&ui, &s.borrow(), &q))
        }
    });
    let s = state.clone();
    let w = ui.as_weak();
    ui.on_jump(move |name, id| {
        if let Some(ui) = w.upgrade() {
            report(&ui, conversation(&ui, &s.borrow(), &name, Some(id)))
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
    let mut args = env::args_os().skip(1);
    let path = args.next().map(PathBuf::from).or_else(adjacent_json);
    if let Some(path) = path {
        match load(&ui, &state, &path) {
            Ok(()) => register_account(&ui, &state.borrow(), &accounts, &path),
            Err(e) => report(&ui, Err(e)),
        }
    }
    if let Ok(registry) = registry_path() {
        if let Ok(data) = std::fs::read(registry) {
            if let Ok(saved) = serde_json::from_slice::<serde_json::Value>(&data) {
                ui.set_persist_accounts(true);
                let previously_active = saved["active"].as_str().unwrap_or("").to_owned();
                if let Some(paths) = saved["paths"].as_array() {
                    for path in paths.iter().filter_map(|p| p.as_str()) {
                        let path = Path::new(path);
                        if let Ok(db) = Store::load(path) {
                            register_account(&ui, &db, &accounts, path)
                        }
                    }
                }
                let desired = accounts
                    .borrow()
                    .iter()
                    .find(|(p, _, _)| p.to_string_lossy() == previously_active)
                    .or_else(|| None)
                    .map(|(p, _, _)| p.clone());
                if let Some(path) = desired {
                    report(&ui, load(&ui, &state, &path))
                }
            }
        }
    }
    ui.show()?;
    if args.next().as_deref() == Some(std::ffi::OsStr::new("--measure")) {
        let output = PathBuf::from(args.next().ok_or("Falta la ruta del informe")?);
        let w = ui.as_weak();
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

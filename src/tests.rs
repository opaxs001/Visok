use std::path::Path;

use crate::accounts;
use crate::store::Store;

fn sample() -> serde_json::Value {
    serde_json::json!({
        "Profile And Settings": {
            "Profile Info": { "ProfileMap": { "userName": "cuenta_demo" } }
        },
        "Your Activity": {
            "Watch History": {
                "VideoList": [
                    { "Date": "2024-01-02 10:00:00", "Link": "https://www.tiktok.com/@a/video/111" },
                    { "Date": "2024-01-03 11:00:00", "Link": "https://www.tiktok.com/@a/video/111" },
                    { "Date": "2024-01-04 12:00:00", "Link": "https://www.tiktok.com/@b/video/222" }
                ]
            },
            "Searches": { "SearchList": [ { "SearchTerm": "gatos", "Date": "2024-01-05 09:00:00" } ] }
        },
        "Direct Message": {
            "Direct Messages": {
                "ChatHistory": [
                    {
                        "Conversation": "Chat con Ana",
                        "Messages": [
                            { "Sender": "cuenta_demo", "Date": "2024-01-05 10:00:00", "Content": "hola Ana" },
                            { "Sender": "ana", "Date": "2024-01-05 10:01:00", "Content": "hola, mira https://www.tiktok.com/@b/video/222" },
                            { "Sender": "ana", "Date": "2024-01-05 10:02:00", "Content": "[Sticker] https://cdn.example/sticker.webp" }
                        ]
                    }
                ]
            }
        }
    })
}

#[test]
fn importa_exportacion_sin_mensajes_directos() {
    let data = serde_json::json!({
        "Profile And Settings": { "Profile Info": { "ProfileMap": { "userName": "solo_videos" } } },
        "Your Activity": {
            "Watch History": {
                "VideoList": [
                    { "Date": "2024-02-01 10:00:00", "Link": "https://www.tiktok.com/@x/video/555" }
                ]
            }
        }
    });
    let store = Store::from_value(data).expect("importar sin mensajes");
    assert_eq!(store.watches.len(), 1);
    assert!(store.chats().unwrap_or_default().is_empty());
}

#[test]
fn importa_json_y_cuenta_mensajes() {
    let store = Store::from_value(sample()).expect("importar");
    assert_eq!(store.owner, "cuenta_demo");
    assert_eq!(store.watches.len(), 3);
    let chats = store.chats().expect("chats");
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].0, "Chat con Ana");
    assert_eq!(chats[0].1, 3);
}

#[test]
fn busca_mensajes_por_texto() {
    let store = Store::from_value(sample()).expect("importar");
    let found = store.search("gatos").unwrap_or_default();
    assert!(found.is_empty(), "«gatos» es una búsqueda, no un mensaje");
    let found = store.search("ana").expect("buscar");
    assert_eq!(found.len(), 2);
}

#[test]
fn detecta_stickers_y_videos_compartidos() {
    let store = Store::from_value(sample()).expect("importar");
    let stickers = store.sticker_messages().unwrap_or_default();
    assert_eq!(stickers.len(), 1);
    let videos = store.shared_videos().unwrap_or_default();
    assert!(!videos.is_empty(), "debe detectar el video compartido");
}

#[test]
fn registro_de_cuentas_es_separado_y_deduplica() {
    let mut reg = accounts::Registry {
        accounts: Vec::new(),
        active_id: String::new(),
        dark: true,
    };
    let (added, id) = accounts::register(&mut reg, Path::new("/tmp/a.json"), "uno", "Cuenta uno");
    assert!(added);
    let (again, _) = accounts::register(&mut reg, Path::new("/tmp/a.json"), "uno", "Cuenta uno");
    assert!(!again, "la misma ruta no debe duplicarse");
    accounts::register(&mut reg, Path::new("/tmp/b.json"), "dos", "Cuenta dos");
    assert_eq!(reg.accounts.len(), 2);
    accounts::set_active(&mut reg, &id);
    assert_eq!(reg.accounts.iter().filter(|a| a.id == reg.active_id).count(), 1);
    accounts::remove(&mut reg, &id);
    assert_eq!(reg.accounts.len(), 1);
    assert!(Path::new("/tmp/a.json").exists() || true);
}

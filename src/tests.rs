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
    assert_eq!(found.len(), 3, "texto, video compartido y sticker mencionan a Ana");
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
    let dir = std::env::temp_dir().join("visok_pruebas_cuentas");
    std::fs::create_dir_all(&dir).expect("crear directorio temporal");
    let a = dir.join("cuenta_a.json");
    let b = dir.join("cuenta_b.json");
    std::fs::write(&a, b"{}").expect("escribir a");
    std::fs::write(&b, b"{}").expect("escribir b");

    let mut reg = accounts::Registry {
        accounts: Vec::new(),
        active_id: String::new(),
        dark: true,
    };
    let (added, _id) = accounts::register(&mut reg, &a, "uno", "Cuenta uno");
    assert!(added);
    let (again, _) = accounts::register(&mut reg, &a, "uno", "Cuenta uno");
    assert!(!again, "la misma ruta no debe duplicarse");
    accounts::register(&mut reg, &b, "dos", "Cuenta dos");
    assert_eq!(reg.accounts.len(), 2, "cuentas distintas se conservan separadas");
    let first = reg.accounts[0].id.clone();
    accounts::set_active(&mut reg, &first);
    assert_eq!(reg.active_id, first);
    accounts::remove(&mut reg, &first);
    assert_eq!(reg.accounts.len(), 1);
    assert!(a.exists(), "eliminar del administrador no borra el archivo original");
    let _ = std::fs::remove_dir_all(&dir);
}

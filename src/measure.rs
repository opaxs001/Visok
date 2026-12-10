use super::*;
use serde_json::{Value, json};
use slint::Model;
use std::time::Instant;

fn stats(mut ms: Vec<f64>) -> Value {
    ms.sort_by(f64::total_cmp);
    json!({"p50_ms":ms[ms.len()/2],"p95_ms":ms[(ms.len()*95).div_ceil(100)-1],"max_ms":ms.last()})
}

pub fn run(ui: &ChatWindow, db: &Store) -> Result<Value> {
    let chats = db.chats()?;
    let mut terms = Vec::new();
    for (chat, _) in &chats {
        let rows = db.conversation(chat)?;
        for row in rows.iter().step_by((rows.len() / 16).max(1)) {
            let query = row
                .body
                .split_whitespace()
                .take(3)
                .collect::<Vec<_>>()
                .join(" ");
            if !query.is_empty() {
                terms.push((query, chat.clone(), row.id))
            }
        }
    }
    if terms.is_empty() {
        return Err("No hay mensajes de prueba".into());
    }
    let mut searches = Vec::new();
    let mut jumps = Vec::new();
    for i in 0..60 {
        let (q, chat, id) = &terms[i % terms.len()];
        let start = Instant::now();
        ui.set_query(q.clone().into());
        ui.invoke_search(q.clone().into());
        let _frame = ui.window().take_snapshot()?;
        searches.push(start.elapsed().as_secs_f64() * 1000.);
        if !ui.get_messages().iter().any(|m| m.key == *id) {
            return Err("Falta el mensaje esperado en los resultados.".into());
        }
        let start = Instant::now();
        ui.invoke_jump(chat.clone().into(), *id);
        let frame = ui.window().take_snapshot()?;
        jumps.push(start.elapsed().as_secs_f64() * 1000.);
        if ui.get_selected() != *id
            || !frame
                .as_slice()
                .iter()
                .any(|p| p.r == 213 && p.g == 235 && p.b == 137)
        {
            return Err(format!(
                "El mensaje seleccionado no se vio en la captura de la iteración {i}."
            )
            .into());
        }
    }
    Ok(
        json!({"chats":chats.len(),"messages":chats.iter().map(|c|c.1).sum::<i32>(),
        "watches":db.counts[0],"unique":db.counts[1],"external":db.sections.get("Actividad externa").map_or(0,Vec::len),"samples":searches.len(),"search_to_render":stats(searches),"jump_to_render":stats(jumps)}),
    )
}

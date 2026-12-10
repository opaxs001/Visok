use crate::store;
use crate::ui::ChatWindow;
use slint::ComponentHandle;
use slint::winit_030::WinitWindowAccessor;
use std::cell::RefCell;
use std::rc::Rc;

pub struct Player {
    webview: Option<wry::WebView>,
    playlist: Vec<String>,
}

pub type PlayerState = Rc<RefCell<Player>>;

pub fn new_player() -> PlayerState {
    Rc::new(RefCell::new(Player {
        webview: None,
        playlist: Vec::new(),
    }))
}

fn js_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

const SHELL: &str = r#"<!DOCTYPE html>
<html><head><meta charset="utf-8"><style>
html,body{margin:0;padding:0;background:#000;height:100%;overflow:hidden;font-family:"Segoe UI",Arial,sans-serif}
#bar{height:46px;background:#181a19;color:#eee;display:flex;align-items:center;gap:8px;padding:0 10px;box-sizing:border-box}
#bar button{background:#2a2d2c;color:#eee;border:0;padding:7px 12px;border-radius:6px;cursor:pointer;font-size:13px}
#bar button:hover{background:#3a3e3c}
#bar button:disabled{opacity:.4;cursor:default}
#title{flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:13px;color:#cfd4cc}
iframe{width:100%;height:calc(100% - 46px);border:0;display:block;background:#000}
</style></head><body>
<div id="bar">
<button id="prev" onclick="go(-1)">&#9664; Anterior</button>
<button id="next" onclick="go(1)">Siguiente &#9654;</button>
<div id="title"></div>
<button onclick="openExt()">Abrir en TikTok &#8599;</button>
<button onclick="window.ipc.postMessage('close')">Cerrar &#10005;</button>
</div>
<iframe id="v" allow="autoplay; fullscreen; encrypted-media" allowfullscreen></iframe>
<script>
var videos = %%VIDEOS%%;
var i = %%INDEX%%;
function go(d){ var n = i + d; if (n >= 0 && n < videos.length) { i = n; show(); } }
function show(){
  document.getElementById('v').src = videos[i].embed;
  document.getElementById('title').textContent = videos[i].title;
  document.getElementById('prev').disabled = i <= 0;
  document.getElementById('next').disabled = i >= videos.length - 1;
}
function openExt(){ window.ipc.postMessage('open ' + videos[i].url); }
show();
</script>
</body></html>"#;

fn shell_html(playlist: &[String], index: usize) -> String {
    let items: Vec<String> = playlist
        .iter()
        .map(|u| {
            let embed = store::embed_url(u);
            let id = store::video_id(u);
            let title = if id.is_empty() {
                "Video".to_string()
            } else {
                format!("Video {id}")
            };
            format!(
                "{{embed:{},url:{},title:{}}}",
                js_str(&embed),
                js_str(u),
                js_str(&title)
            )
        })
        .collect();
    let videos = format!("[{}]", items.join(","));
    SHELL
        .replace("%%VIDEOS%%", &videos)
        .replace("%%INDEX%%", &index.to_string())
}

pub fn open(ui: &ChatWindow, state: &PlayerState, playlist: Vec<String>, index: usize) {
    if playlist.is_empty() {
        return;
    }
    let index = index.min(playlist.len() - 1);
    state.borrow_mut().playlist = playlist.clone();
    let html = shell_html(&playlist, index);
    let state_clone = state.clone();
    let ui_weak = ui.as_weak();
    let slint_window = ui.window();
    let result = slint_window.with_winit_window(|winit_window| {
        let handler_state = state_clone.clone();
        let handler_ui = ui_weak.clone();
        let size = winit_window.inner_size();
        // El reproductor ocupa el centro de la ventana para dejar visible la barra de Visok.
        let width = (size.width as f64 * 0.74).max(320.0);
        let height = (size.height as f64 * 0.86).max(280.0);
        let bounds = wry::Rect {
            position: wry::dpi::Position::Logical(wry::dpi::LogicalPosition::new(
                (size.width as f64 - width) / 2.0,
                (size.height as f64 - height) / 2.0 + 20.0,
            )),
            size: wry::dpi::LogicalSize::new(width, height).into(),
        };
        wry::WebViewBuilder::new()
            .with_html(html)
            .with_bounds(bounds)
            .with_ipc_handler(move |request| {
                let msg = request.body().clone();
                handle_ipc(&handler_state, &handler_ui, &msg);
            })
            .build(winit_window)
    });
    match result {
        Some(Ok(webview)) => {
            state.borrow_mut().webview = Some(webview);
        }
        _ => {
            ui.set_notice(
                "No se pudo abrir el reproductor integrado. Usa el botón «Abrir en TikTok» del video."
                    .into(),
            );
        }
    }
}

fn handle_ipc(state: &PlayerState, ui_weak: &slint::Weak<ChatWindow>, msg: &str) {
    let _ = ui_weak;
    if msg == "close" {
        state.borrow_mut().webview = None;
    } else if let Some(rest) = msg.strip_prefix("open ") {
        let url = rest.trim();
        if !url.is_empty() {
            let _ = open::that(url.to_string());
        }
    }
}

pub fn close(state: &PlayerState) {
    state.borrow_mut().webview = None;
}

pub fn is_open(state: &PlayerState) -> bool {
    state.borrow().webview.is_some()
}

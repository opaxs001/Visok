slint::slint! {
#[edition = "1.19"]
import { Button, LineEdit, ListView, ScrollView } from "std-widgets.slint";

export struct Contact { name: string, total: int }
export struct Message { key: int, chat: string, sender: string, stamp: string, body: string, mine: bool, link: string, image: image, has-image: bool, sticker: bool, kind: string }
export struct Account { id: string, path: string, name: string, summary: string, missing: bool }
export struct Watch { date: string, label: string, url: string, vid: string, count: int, first: string, last: string }
export struct Stat { label: string, value: string }
export struct Bar { label: string, value: string, frac: float }
export struct TreeNode { path: string, label: string, kind: string, depth: int, expanded: bool, value: string }

component NavItem inherits Rectangle {
 in property <string> text;
 in property <bool> active;
 in property <color> c-text;
 in property <color> c-muted;
 in property <color> c-active;
 in property <color> c-hover;
 callback clicked();
 height: 36px;
 border-radius: 7px;
 background: active ? c-active : touch.has-hover ? c-hover : transparent;
 Text {
  x: 12px;
  width: parent.width - 24px;
  text: root.text;
  color: active ? c-text : c-muted;
  font-size: 13px;
  font-weight: active ? 700 : 500;
  vertical-alignment: center;
  overflow: elide;
 }
 touch := TouchArea { clicked => { root.clicked(); } }
}

component BarChart inherits VerticalLayout {
 in property <string> title;
 in property <[Bar]> bars;
 in property <color> c-text;
 in property <color> c-muted;
 in property <color> c-accent;
 spacing: 3px;
 Text { text: root.title; color: root.c-text; font-weight: 600; font-size: 13px; }
 for b in root.bars : HorizontalLayout {
  spacing: 6px;
  Text { text: b.label; color: root.c-muted; width: 96px; overflow: elide; font-size: 12px; vertical-alignment: center; }
  Rectangle { height: 13px; background: root.c-accent; width: max(2px, b.frac * 190px); border-radius: 2px; }
  Text { text: b.value; color: root.c-text; font-size: 12px; vertical-alignment: center; }
 }
}

component FilterRow inherits HorizontalLayout {
 in-out property <string> q;
 in-out property <string> kind;
 in-out property <string> from;
 in-out property <string> to;
 in-out property <bool> ascending;
 callback changed();
 spacing: 8px;
 LineEdit { text <=> root.q; placeholder-text: "Buscar"; edited => { root.changed(); } }
 LineEdit { text <=> root.kind; placeholder-text: "Tipo o fuente"; edited => { root.changed(); } }
 LineEdit { text <=> root.from; placeholder-text: "Desde AAAA-MM-DD"; edited => { root.changed(); } }
 LineEdit { text <=> root.to; placeholder-text: "Hasta AAAA-MM-DD"; edited => { root.changed(); } }
 Button { text: root.ascending ? "Más antiguos" : "Más recientes"; clicked => { root.ascending = !root.ascending; root.changed(); } }
}

export component ChatWindow inherits Window {
 title: "Visok";
 preferred-width: 1180px;
 preferred-height: 740px;
 min-width: 760px;
 min-height: 460px;
 background: root.c-bg;
 default-font-family: "Segoe UI";
 default-font-size: 14px;

 in-out property <bool> dark: true;
 property <color> c-bg: root.dark ? #121313 : #f4f4f0;
 property <color> c-panel: root.dark ? #191b1a : #ffffff;
 property <color> c-panel2: root.dark ? #1c1f1d : #eceee8;
 property <color> c-text: root.dark ? #f0f1ee : #191b19;
 property <color> c-muted: root.dark ? #b6beb4 : #5c625a;
 property <color> c-accent: root.dark ? #d5eb89 : #6b8f23;
 property <color> c-hover: root.dark ? #252a25 : #e6e9e1;
 property <color> c-active: root.dark ? #303825 : #e3ebc8;
 property <color> c-border: root.dark ? #3a3c3b : #d9ddd3;
 property <color> c-bubble-mine: root.dark ? #303143 : #dbe7f5;
 property <color> c-bubble-other: root.dark ? #232626 : #ffffff;
 property <color> c-bubble-sel: root.dark ? #3c422e : #e3ebc8;

 in property <[Account]> accounts;
 in property <string> account-path;
 in-out property <bool> persist-accounts: true;
 callback select-account(string);
 callback remove-account(string);
 callback rename-account(string, string);
 callback relocate-account(string);
 callback toggle-persistence();

 in property <[Contact]> contacts;
 in property <[Message]> messages;
 in property <[Watch]> watches;
 in property <[Watch]> records;
 in property <string> active-chat;
 in property <string> info;
 in property <string> notice;
 in property <string> summary;
 in property <string> account;
 in property <string> activity;
 in property <string> recent;
 in property <bool> searching;
 in property <int> selected: -1;
 in property <string> progress;
 in property <bool> importing;

 in property <[Stat]> stats-summary;
 in property <[Bar]> stats-month;
 in property <[Bar]> stats-hour;
 in property <[Bar]> stats-weekday;
 in property <[Stat]> stats-videos;
 in property <[Stat]> stats-chats;
 in property <[Stat]> stats-searches;
 in property <[Stat]> stats-kinds;

 in property <[TreeNode]> tree;
 in property <string> tree-detail;

 in property <[Stat]> chat-stats;
 in property <[Bar]> chat-hours;
 in-out property <bool> show-chat-stats: false;
 callback toggle-chat-stats();

 in-out property <string> records-kind;
 in-out property <string> records-query;
 in-out property <string> records-from;
 in-out property <string> records-to;
 in-out property <bool> records-ascending: false;
 callback filter-records();

 in-out property <string> watch-query;
 in-out property <string> from-date;
 in-out property <string> to-date;
 in-out property <bool> unique: false;
 in-out property <bool> ascending: false;
 callback filter-watch();

 in-out property <string> query;
 in-out property <string> page: "Resumen";
 in-out property <bool> collapsed: false;

 callback navigate(string);
 callback browse();
 callback open-path(string);
 in-out property <string> manual-path;
 callback open-link(string);
 callback search(string);
 callback choose(string);
 callback jump(string, int);
 callback play-video(string);
 callback export-records(string);
 callback export-chat(string);
 callback export-watches(string);
 callback copy-text(string);
 callback tree-toggle(string);
 callback tree-select(string);
 callback toggle-theme();

 public function reveal(row: int) { thread.ensure-row-visible(row, ScrollBehavior.instant); }

 VerticalLayout {
  spacing: 1px;

  Rectangle {
   height: 58px;
   background: root.c-panel;
   HorizontalLayout {
    padding: 14px;
    spacing: 12px;
    Text { text: "◈  Visok"; color: root.c-accent; font-weight: 700; font-size: 19px; vertical-alignment: center; }
    LineEdit { text <=> root.query; placeholder-text: "Buscar en todos los mensajes"; edited(t) => { root.search(t); } }
    if root.query != "" : Button { text: "Limpiar"; clicked => { root.query = ""; root.search(""); } }
    Button { text: root.importing ? "Importando…" : "Abrir JSON / ZIP…"; enabled: !root.importing; clicked => { root.browse(); } }
    Button { text: root.dark ? "☾ Oscuro" : "☀ Claro"; clicked => { root.toggle-theme(); } }
   }
  }

  Rectangle {
   height: 42px;
   background: root.c-panel;
   HorizontalLayout {
    padding-left: 14px;
    padding-right: 14px;
    spacing: 8px;
    Text { text: "Importar"; color: root.c-muted; font-size: 12px; vertical-alignment: center; }
    LineEdit { text <=> root.manual-path; placeholder-text: "Ruta del archivo JSON o ZIP (opcional)"; horizontal-stretch: 1; }
    Button { text: "Abrir ruta"; clicked => { root.open-path(root.manual-path); } }
    Button { text: "Explorar…"; clicked => { root.browse(); } }
   }
  }

  if root.notice != "" : Rectangle {
   height: 30px;
   background: root.c-panel2;
   Text { x: 14px; width: parent.width - 28px; text: root.notice; color: #ffca98; font-size: 12px; vertical-alignment: center; overflow: elide; }
  }

  if root.importing : Rectangle {
   height: 26px;
   background: root.c-panel2;
   Text { x: 14px; width: parent.width - 28px; text: root.progress; color: root.c-muted; font-size: 12px; vertical-alignment: center; overflow: elide; }
  }

  HorizontalLayout {
   spacing: 1px;

   Rectangle {
    width: root.collapsed ? 60px : 196px;
    background: root.c-panel;
    ScrollView {
     VerticalLayout {
      padding: 10px;
      spacing: 2px;
      NavItem { text: root.collapsed ? "☰" : "☰    Contraer"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.collapsed = !root.collapsed; } }
      NavItem { active: root.page == "Resumen"; text: root.collapsed ? "⌂" : "⌂  Inicio"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Resumen"); } }
      NavItem { active: root.page == "Mensajes"; text: root.collapsed ? "✉" : "✉  Conversaciones"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Mensajes"); } }
      NavItem { active: root.page == "Historial"; text: root.collapsed ? "▷" : "▷  Historial de videos"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Historial"); } }
      NavItem { active: root.page == "Línea de tiempo"; text: root.collapsed ? "≡" : "≡  Línea de tiempo"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Línea de tiempo"); } }
      NavItem { active: root.page == "Estadísticas"; text: root.collapsed ? "▥" : "▥  Estadísticas"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Estadísticas"); } }
      NavItem { active: root.page == "Búsquedas"; text: root.collapsed ? "⌕" : "⌕  Búsquedas"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Búsquedas"); } }
      NavItem { active: root.page == "Me gusta"; text: root.collapsed ? "♡" : "♡  Me gusta"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Me gusta"); } }
      NavItem { active: root.page == "Favoritos"; text: root.collapsed ? "☆" : "☆  Favoritos"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Favoritos"); } }
      NavItem { active: root.page == "Comentarios"; text: root.collapsed ? "❝" : "❝  Comentarios"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Comentarios"); } }
      NavItem { active: root.page == "Publicaciones"; text: root.collapsed ? "▣" : "▣  Publicaciones"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Publicaciones"); } }
      NavItem { active: root.page == "Videos compartidos"; text: root.collapsed ? "▶" : "▶  Videos compartidos"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Videos compartidos"); } }
      NavItem { active: root.page == "Seguidores"; text: root.collapsed ? "♙" : "♙  Seguidores"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Seguidores"); } }
      NavItem { active: root.page == "Seguidos"; text: root.collapsed ? "♙" : "♙  Seguidos"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Seguidos"); } }
      NavItem { active: root.page == "Cuentas bloqueadas"; text: root.collapsed ? "⊘" : "⊘  Cuentas bloqueadas"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Cuentas bloqueadas"); } }
      NavItem { active: root.page == "Hashtags y sonidos"; text: root.collapsed ? "#" : "#  Hashtags y sonidos"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Hashtags y sonidos"); } }
      NavItem { active: root.page == "Colecciones"; text: root.collapsed ? "▤" : "▤  Colecciones"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Colecciones"); } }
      NavItem { active: root.page == "Inicio de sesión"; text: root.collapsed ? "⚿" : "⚿  Inicio de sesión"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Inicio de sesión"); } }
      NavItem { active: root.page == "Dispositivos"; text: root.collapsed ? "▭" : "▭  Dispositivos"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Dispositivos"); } }
      NavItem { active: root.page == "Seguridad"; text: root.collapsed ? "◇" : "◇  Seguridad"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Seguridad"); } }
      NavItem { active: root.page == "Publicidad"; text: root.collapsed ? "◎" : "◎  Publicidad"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Publicidad"); } }
      NavItem { active: root.page == "Actividad externa"; text: root.collapsed ? "◎" : "◎  Actividad externa"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Actividad externa"); } }
      NavItem { active: root.page == "En vivos"; text: root.collapsed ? "●" : "●  En vivos"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("En vivos"); } }
      NavItem { active: root.page == "Compras"; text: root.collapsed ? "▦" : "▦  Compras"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Compras"); } }
      NavItem { active: root.page == "Perfil y privacidad"; text: root.collapsed ? "♙" : "♙  Perfil y privacidad"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Perfil y privacidad"); } }
      NavItem { active: root.page == "Explorador JSON"; text: root.collapsed ? "{}" : "{}  Explorador JSON"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Explorador JSON"); } }
      NavItem { active: root.page == "Mis cuentas"; text: root.collapsed ? "◉" : "◉  Mis cuentas"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Mis cuentas"); } }
      NavItem { active: root.page == "Configuración"; text: root.collapsed ? "⚙" : "⚙  Configuración"; c-text: root.c-text; c-muted: root.c-muted; c-active: root.c-active; c-hover: root.c-hover; clicked => { root.navigate("Configuración"); } }
      Rectangle { vertical-stretch: 1; }
     }
    }
   }

   if root.page == "Mensajes" : Rectangle {
    width: 250px;
    background: root.c-panel;
    VerticalLayout {
     padding: 12px;
     spacing: 8px;
     Text { text: "Conversaciones"; color: root.c-text; font-weight: 700; font-size: 18px; height: 38px; }
     ListView {
      for c in root.contacts : Rectangle {
       height: 56px;
       background: c.name == root.active-chat && !root.searching ? root.c-active : hit.has-hover ? root.c-hover : transparent;
       border-radius: 5px;
       HorizontalLayout { padding: 12px; Text { text: c.name; color: root.c-text; overflow: elide; horizontal-stretch: 1; } Text { text: c.total; color: root.c-muted; } }
       hit := TouchArea { clicked => { root.choose(c.name); } }
      }
     }
    }
   }

    if root.page == "Resumen" : ScrollView { VerticalLayout {
     padding: 32px;
     spacing: 18px;
     Text { text: "Inicio"; color: root.c-text; font-size: 30px; font-weight: 700; }
     Text { text: root.account; color: root.c-muted; }
     Rectangle { height: 1px; background: root.c-border; }
     Rectangle {
      background: root.c-panel2;
      border-radius: 10px;
      height: 120px;
      Text { x: 20px; y: 17px; width: parent.width - 40px; text: root.summary; color: root.c-text; font-size: 17px; wrap: word-wrap; }
     }
     Text { text: "Tu actividad"; color: root.c-text; font-size: 19px; font-weight: 700; }
     HorizontalLayout {
      spacing: 30px;
      VerticalLayout { spacing: 5px; Text { text: "Reproducciones por mes"; color: root.c-text; font-weight: 600; } Text { text: root.activity; color: root.c-muted; } }
      VerticalLayout { spacing: 5px; Text { text: "Conversaciones recientes"; color: root.c-text; font-weight: 600; } Text { text: root.recent; color: root.c-muted; } }
     }
     HorizontalLayout { spacing: 10px; Button { text: "Importar exportación"; clicked => { root.browse(); } } Button { text: "Abrir conversaciones"; clicked => { root.navigate("Mensajes"); } } Button { text: "Ver historial"; clicked => { root.navigate("Historial"); } } Button { text: "Estadísticas"; clicked => { root.navigate("Estadísticas"); } } Rectangle { horizontal-stretch: 1; } }
    }}

    if root.page == "Historial" : VerticalLayout {
     padding: 28px;
     spacing: 12px;
     Text { text: "Historial de videos"; color: root.c-text; font-size: 26px; font-weight: 700; }
     HorizontalLayout {
      spacing: 8px;
      LineEdit { text <=> root.watch-query; placeholder-text: "Buscar enlace o ID"; edited => { root.filter-watch(); } }
      LineEdit { text <=> root.from-date; placeholder-text: "Desde AAAA-MM-DD"; edited => { root.filter-watch(); } }
      LineEdit { text <=> root.to-date; placeholder-text: "Hasta AAAA-MM-DD"; edited => { root.filter-watch(); } }
      Button { text: root.unique ? "Videos únicos ✓" : "Historial completo"; clicked => { root.unique = !root.unique; root.filter-watch(); } }
      Button { text: root.ascending ? "Más antiguos" : "Más recientes"; clicked => { root.ascending = !root.ascending; root.filter-watch(); } }
     }
     HorizontalLayout {
      spacing: 8px;
      Text { text: root.watches.length + " resultados"; color: root.c-muted; vertical-alignment: center; }
      Rectangle { horizontal-stretch: 1; }
      Button { text: "Exportar CSV"; clicked => { root.export-watches("csv"); } }
      Button { text: "Exportar JSON"; clicked => { root.export-watches("json"); } }
     }
     ListView {
      for v in root.watches : Rectangle {
       height: 62px;
       background: watchhit.has-hover ? root.c-hover : transparent;
       border-radius: 5px;
       watchhit := TouchArea { clicked => { root.play-video(v.url); } }
       HorizontalLayout {
        padding: 8px;
        spacing: 8px;
        VerticalLayout {
         spacing: 3px;
         horizontal-stretch: 1;
         Text { text: v.label; color: root.c-text; font-weight: 600; overflow: elide; }
         Text { text: v.date + (v.count > 1 ? "  ·  " + v.count + " reproducciones" : ""); color: root.c-muted; font-size: 12px; }
        }
        Button { text: "▶ Reproducir"; clicked => { root.play-video(v.url); } }
        Button { text: "↗"; clicked => { root.open-link(v.url); } }
       }
      }
     }
    }

    if root.page == "Estadísticas" : ScrollView { VerticalLayout {
     padding: 28px;
     spacing: 20px;
     Text { text: "Estadísticas"; color: root.c-text; font-size: 26px; font-weight: 700; }
     if root.stats-summary.length == 0 : Text { text: "Sin datos. Importa una exportación para ver estadísticas."; color: root.c-muted; wrap: word-wrap; }
     VerticalLayout {
      spacing: 6px;
      for s in root.stats-summary : Rectangle {
       background: root.c-panel2;
       border-radius: 8px;
       height: 50px;
       HorizontalLayout { padding: 12px; spacing: 10px; Text { text: s.label; color: root.c-muted; font-size: 13px; horizontal-stretch: 1; vertical-alignment: center; overflow: elide; } Text { text: s.value; color: root.c-text; font-size: 18px; font-weight: 700; vertical-alignment: center; } }
      }
     }
     HorizontalLayout {
      spacing: 30px;
      BarChart { title: "Actividad por mes"; bars: root.stats-month; c-text: root.c-text; c-muted: root.c-muted; c-accent: root.c-accent; horizontal-stretch: 1; }
      BarChart { title: "Actividad por hora"; bars: root.stats-hour; c-text: root.c-text; c-muted: root.c-muted; c-accent: root.c-accent; horizontal-stretch: 1; }
     }
     BarChart { title: "Actividad por día de la semana"; bars: root.stats-weekday; c-text: root.c-text; c-muted: root.c-muted; c-accent: root.c-accent; }
     HorizontalLayout {
      spacing: 30px;
      VerticalLayout {
       spacing: 4px;
       horizontal-stretch: 1;
       Text { text: "Videos más reproducidos"; color: root.c-text; font-weight: 600; }
       for s in root.stats-videos : HorizontalLayout { spacing: 8px; Text { text: s.label; color: root.c-muted; font-size: 13px; horizontal-stretch: 1; overflow: elide; } Text { text: s.value; color: root.c-text; font-size: 13px; } }
      }
      VerticalLayout {
       spacing: 4px;
       horizontal-stretch: 1;
       Text { text: "Conversaciones más activas"; color: root.c-text; font-weight: 600; }
       for s in root.stats-chats : HorizontalLayout { spacing: 8px; Text { text: s.label; color: root.c-muted; font-size: 13px; horizontal-stretch: 1; overflow: elide; } Text { text: s.value; color: root.c-text; font-size: 13px; } }
      }
     }
     HorizontalLayout {
      spacing: 30px;
      VerticalLayout {
       spacing: 4px;
       horizontal-stretch: 1;
       Text { text: "Búsquedas frecuentes"; color: root.c-text; font-weight: 600; }
       for s in root.stats-searches : HorizontalLayout { spacing: 8px; Text { text: s.label; color: root.c-muted; font-size: 13px; horizontal-stretch: 1; overflow: elide; } Text { text: s.value; color: root.c-text; font-size: 13px; } }
      }
      VerticalLayout {
       spacing: 4px;
       horizontal-stretch: 1;
       Text { text: "Mensajes por tipo"; color: root.c-text; font-weight: 600; }
       for s in root.stats-kinds : HorizontalLayout { spacing: 8px; Text { text: s.label; color: root.c-muted; font-size: 13px; horizontal-stretch: 1; overflow: elide; } Text { text: s.value; color: root.c-text; font-size: 13px; } }
      }
     }
     Rectangle { vertical-stretch: 1; }
    }}

    if root.page == "Explorador JSON" : HorizontalLayout {
     spacing: 12px;
     padding: 20px;
     VerticalLayout {
      spacing: 8px;
      horizontal-stretch: 1;
      Text { text: "Explorador JSON"; color: root.c-text; font-size: 24px; font-weight: 700; }
      Text { text: "Estructura original de la exportación. Haz clic en un elemento para ver su detalle."; color: root.c-muted; font-size: 12px; }
      ListView {
       for n in root.tree : Rectangle {
        height: 30px;
        background: trehit.has-hover ? root.c-hover : transparent;
        border-radius: 4px;
        HorizontalLayout {
         padding-left: 6px + n.depth * 16px;
         spacing: 6px;
         if n.kind == "object" || n.kind == "array" : Button { text: n.expanded ? "▾" : "▸"; clicked => { root.tree-toggle(n.path); } }
         Text { text: n.label; color: root.c-text; font-size: 13px; overflow: elide; horizontal-stretch: 1; vertical-alignment: center; }
         Text { text: n.kind; color: root.c-muted; font-size: 11px; vertical-alignment: center; }
         Text { text: n.value; color: root.c-muted; font-size: 12px; overflow: elide; vertical-alignment: center; }
        }
        trehit := TouchArea { clicked => { root.tree-select(n.path); } }
       }
      }
     }
     Rectangle {
      width: 340px;
      background: root.c-panel2;
      border-radius: 8px;
      VerticalLayout {
       padding: 14px;
       spacing: 8px;
       Text { text: "Detalle"; color: root.c-text; font-weight: 700; }
       ScrollView { Text { text: root.tree-detail; color: root.c-text; font-size: 12px; wrap: word-wrap; } }
       HorizontalLayout { spacing: 8px; Button { text: "Copiar valor"; clicked => { root.copy-text(root.tree-detail); } } }
      }
     }
    }

    if root.page == "Mis cuentas" : ScrollView { VerticalLayout {
     padding: 28px;
     spacing: 12px;
     Text { text: "Mis cuentas"; color: root.c-text; font-size: 26px; font-weight: 700; }
     Text { text: "Visok recuerda las rutas de tus exportaciones. Los archivos permanecen en su ubicación original y nunca se modifican ni se eliminan."; color: root.c-muted; wrap: word-wrap; }
     HorizontalLayout {
      spacing: 8px;
      Button { text: root.persist-accounts ? "Recordar cuentas: activado" : "Recordar cuentas: desactivado"; clicked => { root.toggle-persistence(); } }
      Button { text: "Añadir JSON / ZIP"; clicked => { root.browse(); } }
     }
     Text { text: "Las rutas y preferencias se almacenan localmente en tu equipo."; color: root.c-muted; font-size: 12px; }
     ListView {
      for a in root.accounts : Rectangle {
       height: 78px;
       background: root.c-panel2;
       border-radius: 6px;
       HorizontalLayout {
        padding: 10px;
        spacing: 10px;
        VerticalLayout {
         spacing: 4px;
         horizontal-stretch: 1;
         LineEdit { text: a.name; edited(t) => { root.rename-account(a.id, t); } }
         Text { text: a.summary + (a.path == root.account-path ? "  ·  Activa" : "") + (a.missing ? "  ·  No encontrada" : ""); color: root.c-muted; font-size: 12px; overflow: elide; }
        }
        Button { text: "Abrir"; enabled: !a.missing; clicked => { root.select-account(a.path); } }
        Button { text: "Reubicar"; clicked => { root.relocate-account(a.id); } }
        Button { text: "Quitar"; clicked => { root.remove-account(a.id); } }
       }
      }
     }
    }}

    if root.page == "Configuración" : ScrollView { VerticalLayout {
     padding: 28px;
     spacing: 16px;
     Text { text: "Configuración"; color: root.c-text; font-size: 26px; font-weight: 700; }
     HorizontalLayout { spacing: 10px; Text { text: "Tema oscuro"; color: root.c-text; vertical-alignment: center; } Button { text: root.dark ? "Activado" : "Desactivado"; clicked => { root.toggle-theme(); } } }
     Text { text: "Las preferencias se guardan localmente en tu equipo."; color: root.c-muted; wrap: word-wrap; }
     Rectangle { height: 1px; background: root.c-border; }
     Text { text: "Acerca de Visok"; color: root.c-text; font-size: 18px; font-weight: 700; }
     Text { text: "Visok explora y analiza tus datos exportados de TikTok de forma local y privada. Ningún dato sale de tu equipo."; color: root.c-muted; wrap: word-wrap; }
     Rectangle { vertical-stretch: 1; }
    }}

    if root.page != "Mensajes" && root.page != "Resumen" && root.page != "Historial" && root.page != "Estadísticas" && root.page != "Explorador JSON" && root.page != "Mis cuentas" && root.page != "Configuración" : VerticalLayout {
     padding: 28px;
     spacing: 12px;
     Text { text: root.page; color: root.c-text; font-size: 26px; font-weight: 700; }
     FilterRow {
      q <=> root.records-query;
      kind <=> root.records-kind;
      from <=> root.records-from;
      to <=> root.records-to;
      ascending <=> root.records-ascending;
      changed => { root.filter-records(); }
     }
     HorizontalLayout {
      spacing: 8px;
      Text { text: root.records.length + " registros"; color: root.c-muted; vertical-alignment: center; }
      Rectangle { horizontal-stretch: 1; }
      Button { text: "Exportar CSV"; clicked => { root.export-records("csv"); } }
      Button { text: "Exportar JSON"; clicked => { root.export-records("json"); } }
     }
     if root.records.length == 0 : Text { text: "Sin registros en esta sección."; color: root.c-muted; }
     ListView {
      for r in root.records : Rectangle {
       height: 60px;
       background: rh.has-hover ? root.c-hover : transparent;
       border-radius: 5px;
       rh := TouchArea { clicked => { if r.url != "" { root.open-link(r.url); } } }
       HorizontalLayout {
        padding: 8px;
        spacing: 8px;
        VerticalLayout {
         spacing: 3px;
         horizontal-stretch: 1;
         Text { text: r.label; color: root.c-text; font-weight: 600; overflow: elide; }
         Text { text: r.date; color: root.c-muted; font-size: 12px; overflow: elide; }
        }
        if r.url != "" : Button { text: "▶"; clicked => { root.play-video(r.url); } }
        if r.url != "" : Button { text: "↗"; clicked => { root.open-link(r.url); } }
       }
      }
     }
    }

   VerticalLayout {
    visible: root.page == "Mensajes";
    horizontal-stretch: 1;
    padding: 22px;
    spacing: 9px;
    HorizontalLayout {
     spacing: 10px;
     Text { text: root.searching ? "Resultados de búsqueda" : root.active-chat == "" ? "Mensajes" : root.active-chat; color: root.c-text; font-size: 22px; font-weight: 700; overflow: elide; horizontal-stretch: 1; }
     if !root.searching && root.active-chat != "" : Button { text: root.show-chat-stats ? "Ocultar estadísticas" : "Estadísticas"; clicked => { root.toggle-chat-stats(); } }
     if !root.searching && root.active-chat != "" : Button { text: "Exportar CSV"; clicked => { root.export-chat("csv"); } }
     if !root.searching && root.active-chat != "" : Button { text: "Exportar TXT"; clicked => { root.export-chat("txt"); } }
     if !root.searching && root.active-chat != "" : Button { text: "Exportar JSON"; clicked => { root.export-chat("json"); } }
    }
    Text { text: root.info; color: root.c-muted; font-size: 13px; }
    if root.show-chat-stats && !root.searching : ScrollView {
     Rectangle {
      background: root.c-panel2;
      border-radius: 8px;
      VerticalLayout {
       padding: 14px;
       spacing: 10px;
       Text { text: "Estadísticas de la conversación"; color: root.c-text; font-weight: 700; font-size: 16px; }
       VerticalLayout {
        spacing: 5px;
        for s in root.chat-stats : Rectangle {
         background: root.c-panel;
         border-radius: 6px;
         height: 40px;
         HorizontalLayout { padding: 10px; spacing: 8px; Text { text: s.label; color: root.c-muted; font-size: 12px; horizontal-stretch: 1; vertical-alignment: center; overflow: elide; } Text { text: s.value; color: root.c-text; font-size: 15px; font-weight: 700; vertical-alignment: center; } }
        }
       }
       BarChart { title: "Actividad por hora"; bars: root.chat-hours; c-text: root.c-text; c-muted: root.c-muted; c-accent: root.c-accent; }
      }
     }
    }
    thread := ListView {
     for m in root.messages : Rectangle {
      height: bubble.height + 9px;
      bubble := Rectangle {
       width: min(parent.width * 0.75, max(185px, min(480px, contents.preferred-width + 32px)));
       x: m.mine && !root.searching ? parent.width - self.width - 6px : 6px;
       height: contents.preferred-height + 16px;
       background: m.key == root.selected ? root.c-bubble-sel : m.mine && !root.searching ? root.c-bubble-mine : root.c-bubble-other;
       border-radius: 8px;
       Rectangle { x: 0px; width: 3px; background: m.key == root.selected ? root.c-accent : transparent; }
       contents := VerticalLayout {
        x: 11px;
        y: 8px;
        width: parent.width - 22px;
        spacing: 4px;
        Text { text: (root.searching ? m.chat + "  ·  " : "") + m.sender + "  ·  " + m.stamp; color: root.c-muted; font-size: 12px; }
        if m.sticker && m.has-image : Image { source: m.image; width: 200px; height: 200px; image-fit: contain; }
        if m.sticker && !m.has-image : Text { text: "Sticker no disponible"; color: root.c-muted; font-size: 12px; }
        if m.kind == "video" : Button { text: "▶ Reproducir video"; clicked => { root.play-video(m.body); } }
        if m.kind != "video" && !m.sticker : Text { text: m.body; color: root.c-text; wrap: word-wrap; }
        if m.link != "" && !root.searching && m.kind != "video" : Button { text: "Abrir enlace ↗"; clicked => { root.open-link(m.link); } }
       }
      }
      if root.searching : TouchArea { clicked => { root.jump(m.chat, m.key); } }
     }
    }
   }
  }
 }
}
}


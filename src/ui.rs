slint::slint! {
#[edition = "1.19"]
import { Button, LineEdit, ListView, ScrollView } from "std-widgets.slint";
export struct Contact { name: string, total: int }
export struct Message { key: int, chat: string, sender: string, stamp: string, body: string, mine: bool, link: string }
export struct Account { path: string, name: string, summary: string }
export struct Watch { date: string, label: string, url: string }

component NavItem inherits Rectangle {
 in property <string> text;
 in property <bool> active;
 callback clicked();
 height: 40px; border-radius: 7px;
 background: active ? #303825 : touch.has-hover ? #292b2a : transparent;
 Text { x:12px; width:parent.width - 24px; text:root.text; color:root.active ? #d5eb89 : #b7bcb7; font-size:13px; font-weight:root.active ? 700 : 500; vertical-alignment:center; overflow:elide; }
 touch := TouchArea { clicked => {root.clicked();} }
}
export component ChatWindow inherits Window {
title:"Visor"; preferred-width:1100px; preferred-height:700px; min-width:700px; min-height:420px;
background:#121313; default-font-family:"Segoe UI"; default-font-size:14px;
in property <[Account]> accounts; in property <string> account-path; in-out property <bool> persist-accounts; callback toggle-persistence(bool);
callback select-account(string); callback remove-account(string);
in property <[Contact]> contacts; in property <[Message]> messages; in property <[Watch]> watches; in property <[Watch]> records;
in property <string> active-chat; in property <string> info; in property <string> notice;
in property <string> summary; in property <string> account; in property <string> activity; in property <string> recent;
in property <bool> searching; in property <int> selected:-1;
in-out property <string> records-kind; in-out property <string> records-query; in-out property <string> records-from; in-out property <string> records-to; in-out property <bool> records-ascending; callback filter-records();
in-out property <string> watch-query; in-out property <string> from-date; in-out property <string> to-date; in-out property <bool> unique; in-out property <bool> ascending;
callback filter-watch();
in-out property <string> query; in-out property <string> page:"Resumen"; in-out property <bool> collapsed:false;
callback browse(); callback search(string); callback choose(string); callback jump(string,int); callback open-link(string); callback navigate(string);
public function reveal(row:int) { thread.ensure-row-visible(row,ScrollBehavior.instant); }
VerticalLayout {
 spacing:1px;
 Rectangle { height:60px; background:#181a19;
 HorizontalLayout { padding:14px; spacing:12px;
 Text {text:"◈  Visor";color:#d5eb89;font-weight:700;font-size:19px;vertical-alignment:center;}
 LineEdit {text <=> root.query; placeholder-text:"Buscar en todos los mensajes"; edited(t)=>{root.search(t);} accepted=>{if root.searching && root.messages.length>0 {root.jump(root.messages[0].chat,root.messages[0].key);}} }
 if root.query!="" : Button {text:"Limpiar";clicked=>{root.query="";root.search("");}}
 Button {text:"Abrir JSON…";clicked=>{root.browse();}}
 }}
 HorizontalLayout {spacing:1px;
 Rectangle {width:root.collapsed ? 62px : 190px; background:#191b1a;
 ScrollView { VerticalLayout {padding:10px;spacing:3px;
 NavItem {text:root.collapsed ? "☰" : "☰    Navegación";clicked=>{root.collapsed=!root.collapsed;}}
 NavItem {active:root.page=="Resumen";text:root.collapsed ? "⌂" : "⌂  Resumen";clicked=>{root.navigate("Resumen");}}
 NavItem {active:root.page=="Mensajes";text:root.collapsed ? "✉" : "✉  Mensajes";clicked=>{root.navigate("Mensajes");}}
 NavItem {active:root.page=="Historial";text:root.collapsed ? "▷" : "▷  Historial";clicked=>{root.navigate("Historial");}}
 NavItem {active:root.page=="Me gusta";text:root.collapsed ? "♡" : "♡  Me gusta";clicked=>{root.navigate("Me gusta");}}
 NavItem {active:root.page=="Favoritos";text:root.collapsed ? "☆" : "☆  Favoritos";clicked=>{root.navigate("Favoritos");}}
 NavItem {active:root.page=="Búsquedas";text:root.collapsed ? "⌕" : "⌕  Búsquedas";clicked=>{root.navigate("Búsquedas");}}
 NavItem {active:root.page=="Contactos";text:root.collapsed ? "♙" : "♙  Contactos";clicked=>{root.navigate("Contactos");}}
 NavItem {active:root.page=="Publicaciones";text:root.collapsed ? "▣" : "▣  Publicaciones";clicked=>{root.navigate("Publicaciones");}}
 NavItem {active:root.page=="Seguridad";text:root.collapsed ? "◇" : "◇  Seguridad";clicked=>{root.navigate("Seguridad");}}
 NavItem {active:root.page=="Actividad externa";text:root.collapsed ? "◎" : "◎  Actividad externa";clicked=>{root.navigate("Actividad externa");}}
 NavItem {active:root.page=="Línea de tiempo";text:root.collapsed ? "≡" : "≡  Línea de tiempo";clicked=>{root.navigate("Línea de tiempo");}}
 NavItem {active:root.page=="Estadísticas";text:root.collapsed ? "▥" : "▥  Estadísticas";clicked=>{root.navigate("Estadísticas");}}
 NavItem {active:root.page=="Perfil y privacidad";text:root.collapsed ? "♙" : "♙  Perfil y privacidad";clicked=>{root.navigate("Perfil y privacidad");}}
 NavItem {active:root.page=="Mis cuentas";text:root.collapsed ? "◉" : "◉  Mis cuentas";clicked=>{root.navigate("Mis cuentas");}}
 NavItem {active:root.page=="Explorador JSON";text:root.collapsed ? "{}" : "{}  Explorador JSON";clicked=>{root.navigate("Explorador JSON");}}
 Rectangle {vertical-stretch:1;}
 }}}
 if root.page=="Mensajes" : Rectangle {width:250px;background:#191b1a;
 VerticalLayout {padding:12px;spacing:8px;
 Text {text:"Conversaciones";color:#eeeeeb;font-weight:700;font-size:18px;height:38px;}
 ListView {for c in root.contacts : Rectangle {height:58px;background:c.name==root.active-chat && !root.searching ? #343d29 : hit.has-hover ? #2c2e2e : transparent;border-radius:5px;
 HorizontalLayout {padding:12px;Text{text:c.name;color:#eceee9;overflow:elide;horizontal-stretch:1;} Text{text:c.total;color:#b8bcb5;}}
 hit:=TouchArea{clicked=>{root.choose(c.name);}}
 }}
 }}
 if root.page=="Resumen" : VerticalLayout {padding:32px;spacing:18px;
 Text{text:"Resumen";color:#f0f1ee;font-size:30px;font-weight:700;}
 Text{text:root.account;color:#b6beb4;}
 Rectangle{height:1px;background:#3a3c3b;}
 Rectangle {background:#1c1f1d;border-radius:10px;height:120px;
 Text{x:20px;y:17px;width:parent.width - 40px;text:root.summary;color:#f0f1ee;font-size:18px;wrap:word-wrap;}
}
 Text{text:"Tu actividad";color:#f0f1ee;font-size:19px;font-weight:700;}
 HorizontalLayout { spacing:30px;
 VerticalLayout {spacing:5px; Text{text:"Reproducciones por mes";color:#eeeeeb;font-weight:600;} Text{text:root.activity;color:#b6beb4;wrap:word-wrap;} }
 VerticalLayout {spacing:5px; Text{text:"Conversaciones";color:#eeeeeb;font-weight:600;} Text{text:root.recent;color:#b6beb4;wrap:word-wrap;} }
 }
 HorizontalLayout{spacing:10px;Button{text:"Abrir mensajes";clicked=>{root.navigate("Mensajes");}} Button{text:"Ver historial";clicked=>{root.navigate("Historial");}} Rectangle{horizontal-stretch:1;}}
 Rectangle{vertical-stretch:1;}
 }
 if root.page=="Historial" : VerticalLayout {padding:28px;spacing:12px;
 Text{text:"Historial de videos";color:#f0f1ee;font-size:26px;font-weight:700;}
 HorizontalLayout {spacing:8px;
 LineEdit {text <=> root.watch-query; placeholder-text:"Buscar enlace"; edited=>{root.filter-watch();}}
 LineEdit {text <=> root.from-date; placeholder-text:"Desde AAAA-MM-DD"; edited=>{root.filter-watch();}}
 LineEdit {text <=> root.to-date; placeholder-text:"Hasta AAAA-MM-DD"; edited=>{root.filter-watch();}}
 Button {text:root.unique ? "Videos únicos ✓" : "Historial completo"; clicked=>{root.unique=!root.unique;root.filter-watch();}}
 Button {text:root.ascending ? "Más antiguos" : "Más recientes";clicked=>{root.ascending=!root.ascending;root.filter-watch();}}
 }
 Text{text:root.watches.length + " resultados";color:#b6beb4;}
 ListView {for v in root.watches : Rectangle {height:64px;background:watchhit.has-hover ? #252a25 : transparent;
 VerticalLayout{padding:8px;spacing:3px;Text{text:v.label;color:#f0f1ee;font-weight:600;}Text{text:v.date;color:#b6beb4;font-size:12px;}}
 watchhit:=TouchArea{clicked=>{root.open-link(v.url);}}
 }}
 }
 if root.page=="Mis cuentas" : VerticalLayout {padding:28px;spacing:12px;
 Text{text:"Mis cuentas";color:#f0f1ee;font-size:26px;font-weight:700;}
 Text{text:"El visor recuerda las rutas de los JSON. Los archivos permanecen en su ubicación original.";color:#b6beb4;wrap:word-wrap;}
 Button{text:root.persist-accounts ? "Recordar cuentas: activado" : "Recordar cuentas: desactivado";clicked=>{root.toggle-persistence(!root.persist-accounts);}}
 Text{text:"Las rutas guardadas no tienen cifrado adicional.";color:#b6beb4;font-size:12px;}
 Button{text:"Añadir JSON";clicked=>{root.browse();}}
 ListView {for a in root.accounts : Rectangle {height:75px;background:#1c1f1d;border-radius:6px;
 HorizontalLayout {padding:10px;spacing:10px;
 VerticalLayout {spacing:4px;Text{text:a.name+(a.path==root.account-path ? "  ·  Activa" : "");color:#f0f1ee;font-weight:700;}
 Text{text:a.summary;color:#b6beb4;font-size:12px;overflow:elide;}}
 Button{text:"Abrir";clicked=>{root.select-account(a.path);}}
 Button{text:"Quitar";clicked=>{root.remove-account(a.path);}}
 }
 }}
 }
 if root.page!="Mensajes" && root.page!="Resumen" && root.page!="Historial" && root.page!="Mis cuentas" : VerticalLayout {padding:28px;spacing:12px;
 Text{text:root.page;color:#f0f1ee;font-size:26px;font-weight:700;}
 HorizontalLayout {spacing:8px;
 LineEdit {text <=> root.records-query;placeholder-text:"Buscar";edited=>{root.filter-records();}}
 LineEdit {text <=> root.records-kind;placeholder-text:"Tipo o fuente";edited=>{root.filter-records();}}
 LineEdit {text <=> root.records-from;placeholder-text:"Desde AAAA-MM-DD";edited=>{root.filter-records();}}
 LineEdit {text <=> root.records-to;placeholder-text:"Hasta AAAA-MM-DD";edited=>{root.filter-records();}}
 Button {text:root.records-ascending ? "Más antiguos" : "Más recientes";clicked=>{root.records-ascending=!root.records-ascending;root.filter-records();}}
 }
 Text{text:root.records.length + " registros";color:#b6beb4;}
 ListView {for r in root.records : Rectangle {height:64px;background:rh.has-hover ? #252a25 : transparent;
 VerticalLayout{padding:8px;spacing:3px;Text{text:r.label;color:#f0f1ee;font-weight:600;overflow:elide;}Text{text:r.date;color:#b6beb4;font-size:12px;}}
 rh:=TouchArea{clicked=>{if r.url!="" {root.open-link(r.url);}}}
 }}
 }
 VerticalLayout {visible:root.page=="Mensajes";padding:22px;spacing:9px;
 Text{text:root.searching ? "Resultados de búsqueda" : root.active-chat=="" ? "Mensajes" : root.active-chat;color:#f0f1ee;font-size:22px;font-weight:700;overflow:elide;}
 Text{text:root.info;color:#b6beb4;font-size:13px;}
 if root.notice!="" : Text{text:root.notice;color:#ffca98;wrap:word-wrap;}
 thread:=ListView {
 for m in root.messages : Rectangle {height:bubble.height + 9px;
 bubble:=Rectangle {width:min(parent.width * 0.75, max(185px, min(480px, message-body.preferred-width + 32px))); x:m.mine && !root.searching ? parent.width - self.width : 0px;
 height:contents.preferred-height+16px;background:m.key==root.selected ? #3c422e : m.mine && !root.searching ? #303143 : #232626;border-radius:9px;
 Rectangle{x:0px;width:3px;background:m.key==root.selected ? #d5eb89 : transparent;}
 contents:=VerticalLayout{x:11px;y:8px;width:parent.width - 22px;spacing:3px;
 Text{text:(root.searching ? m.chat+"  ·  " : "")+m.sender+"  ·  "+m.stamp;color:#c0c7b9;font-size:12px;wrap:word-wrap;}
 message-body := Text{text:m.body;color:#f0f0ed;wrap:word-wrap;}
 if m.link!="" && !root.searching : Button{text:"Abrir enlace ↗";clicked=>{root.open-link(m.link);}}
 }
 if root.searching : TouchArea{clicked=>{root.jump(m.chat,m.key);}}
 }}
 }
 }
 }
}
}
}

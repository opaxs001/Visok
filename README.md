# Visok

Visok es una aplicación de escritorio para Windows que explora, visualiza y
analiza los datos personales exportados desde TikTok, de forma local y privada.

## Funciones

- Importación de exportaciones de TikTok en **JSON** y **ZIP**, con progreso y
  procesamiento en segundo plano.
- **Administrador de cuentas** persistente: múltiples cuentas, renombrar,
  reubicar archivos, detectar duplicados y recordar la última cuenta.
- **Historial de reproducciones** con videos únicos, conteos y filtros.
- **Reproductor de video integrado** (WebView2) con el embed oficial de TikTok,
  navegación anterior/siguiente y apertura en navegador como alternativa.
- **Conversaciones** estilo mensajería: burbujas, búsqueda global y por chat,
  filtros, estadísticas por conversación y exportación.
- **Stickers automáticos**: detección, descarga asíncrona y caché local.
- Secciones: línea de tiempo, estadísticas con gráficos, búsquedas, Me gusta,
  favoritos, comentarios, publicaciones, videos compartidos, seguidores,
  seguidos, bloqueadas, hashtags y sonidos, colecciones, inicio de sesión,
  dispositivos, perfil y privacidad, publicidad, actividad externa y más.
- **Explorador JSON** con árbol expandible, detalle y copiado.
- **Exportación** de registros, historial y conversaciones en CSV, JSON y TXT.
- Tema claro y oscuro con preferencias persistentes.

Todo el procesamiento se realiza localmente. Ningún dato sale de tu equipo.

## Uso

1. En TikTok, solicita tu exportación de datos (`user_data_tiktok.json` o el ZIP).
2. Abre Visok y pulsa **«Abrir JSON / ZIP…»** para importar el archivo.
3. Explora las secciones desde la barra lateral. Haz clic en un video para
   reproducirlo dentro de Visok.

Tus cuentas y preferencias se guardan en `%LOCALAPPDATA%\Visok`. Los archivos
originales nunca se modifican ni se eliminan.

## Compilación

Requiere Rust (stable) en Windows. Para compilar en modo release:

```powershell
.\build-windows.ps1
```

Esto genera `dist\Visok.exe` y `Visok.zip`.

También puedes compilar manualmente:

```powershell
cargo build --release --target x86_64-pc-windows-msvc
```

El ejecutable queda en `target\x86_64-pc-windows-msvc\release\Visok.exe`.

## Distribución

El repositorio incluye un workflow de GitHub Actions
(`.github/workflows/windows.yml`) que compila Visok en Windows y publica
`Visok.exe` y `Visok.zip` como artefactos descargables.

## Licencia

MIT.

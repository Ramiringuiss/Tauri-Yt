# YouTube Music Desktop (Tauri v2)

Cliente de escritorio ligero para YouTube Music construido con Rust y Tauri v2, sin framework frontend intermedio. Carga directamente `https://music.youtube.com` sobre el WebView nativo del sistema e integra en tiempo de compilación bloqueo de anuncios, Discord Rich Presence, controles multimedia del sistema e ícono en la bandeja.

## Características implementadas

- **Sin framework frontend**: WebView directo hacia `https://music.youtube.com` con persistencia de sesión en disco (`data_directory` dentro de `app_local_data_dir()/webview`, `incognito(false)`) y tamaño inicial de ventana de `1280x800`.
- **Bloqueador de anuncios nativo (`scripts/adblock.js`)**: Inyectado con `.initialization_script(...)` en tres capas (limpieza de respuestas JSON de `/youtubei/v1/player` y `/youtubei/v1/next`, `MutationObserver` de respaldo sobre `.ad-showing` y CSS para ocultar banners y popups promocionales).
- **Discord Rich Presence en modo Listening (`scripts/discord_rpc.js` + `src/lib.rs`)**: Muestra título, artista, carátula de mayor resolución y barra de progreso en vivo cuando la reproducción está activa. Se reconecta automáticamente si Discord se inicia o reinicia después de abrir la aplicación.
- **Controles multimedia del sistema (`souvlaki`)**: Integración nativa con MPRIS en Linux y SMTC (System Media Transport Controls) en Windows, exponiendo metadatos, estado de reproducción y respuesta a teclas multimedia (`Play`, `Pause`, `Toggle`, `Next`, `Previous`).
- **Bandeja del sistema y ejecución en segundo plano**: Ícono en el System Tray con menú contextual (`Mostrar / Ocultar`, `Reproducir / Pausar`, `Siguiente`, `Anterior` y `Salir`), alternancia de visibilidad con clic izquierdo y minimizado a la bandeja al presionar el botón cerrar de la ventana.

## Requisitos del sistema

### Herramientas base (ambas plataformas)

- [Rust](https://www.rust-lang.org/tools/install) (toolchain estable, edición 2021) y Cargo.
- CLI de Tauri v2 (`cargo install tauri-cli --version "^2.0.0"`).

### Linux

Se requieren las librerías de desarrollo de GTK / WebKitGTK 4.1, D-Bus y los plugins de GStreamer necesarios para decodificar los flujos de audio y video de YouTube Music en WebKitGTK:

- **WebKitGTK y sistema base**:
  - `webkit2gtk-4.1` (paquete de desarrollo, por ejemplo `libwebkit2gtk-4.1-dev` en Debian/Ubuntu o `webkit2gtk-4.1` en Arch/Fedora)
  - `gtk3`, `dbus`, `openssl`, `librsvg`, `libxdo` / herramientas de compilación C (`gcc`, `pkg-config`)
- **Plugins de GStreamer**:
  - `gst-plugins-base`
  - `gst-plugins-good`
  - `gst-plugins-bad`
  - `gst-plugins-ugly`
  - `gst-libav`

Ejemplo en Arch Linux:

```bash
sudo pacman -S --needed base-devel webkit2gtk-4.1 gtk3 dbus librsvg \
  gst-plugins-base gst-plugins-good gst-plugins-bad gst-plugins-ugly gst-libav
```

Ejemplo en Debian / Ubuntu:

```bash
sudo apt install -y build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev \
  libdbus-1-dev librsvg2-dev libssl-dev \
  gstreamer1.0-plugins-base gstreamer1.0-plugins-good \
  gstreamer1.0-plugins-bad gstreamer1.0-plugins-ugly gstreamer1.0-libav
```

### Windows

- Microsoft Edge **WebView2 Runtime** (preinstalado en Windows 10/11 actualizados).
- **Visual Studio Build Tools** con el workload "Desktop development with C++" (MSVC y Windows SDK).

## Compilación y ejecución

### Modo desarrollo

```bash
cargo tauri dev
```

### Compilación nativa de producción

```bash
cargo tauri build
```

El binario compilado se genera en `target/release/ytmusic-desktop` (en Windows: `target/release/ytmusic-desktop.exe`) junto con los instaladores configurados en `target/release/bundle/`.

### Empaquetado AppImage en Linux

En distribuciones Linux modernas (como Arch o sistemas con librerías recientes donde `linuxdeploy` falla al hacer strip), ejecuta:

```bash
NO_STRIP=true APPIMAGE_EXTRACT_AND_RUN=1 cargo tauri build --bundles appimage
```

El paquete resultante quedará en `target/release/bundle/appimage/`.

## Instalación local en Linux

Si compilaste el binario nativo con `cargo tauri build` y deseas instalarlo únicamente para tu usuario:

1. Copia el binario compilado a `~/.local/bin/`:

   ```bash
   mkdir -p ~/.local/bin
   cp target/release/ytmusic-desktop ~/.local/bin/ytmusic-desktop
   chmod +x ~/.local/bin/ytmusic-desktop
   ```

2. Copia el ícono a `~/.local/share/icons/`:

   ```bash
   mkdir -p ~/.local/share/icons
   cp icons/icon.png ~/.local/share/icons/ytmusic-desktop.png
   ```

3. Crea el lanzador de escritorio en `~/.local/share/applications/ytmusic-desktop.desktop`:

   ```ini
   [Desktop Entry]
   Name=YouTube Music
   Comment=Cliente de escritorio para YouTube Music
   Exec=/home/TU_USUARIO/.local/bin/ytmusic-desktop
   Icon=/home/TU_USUARIO/.local/share/icons/ytmusic-desktop.png
   Terminal=false
   Type=Application
   Categories=AudioVideo;Audio;Music;Player;
   StartupWMClass=ytmusic-desktop
   ```

   Reemplaza `TU_USUARIO` por tu nombre de usuario (o usa la ruta absoluta a tu `$HOME`) y actualiza la caché de aplicaciones si es necesario:

   ```bash
   update-desktop-database ~/.local/share/applications
   ```

## Personalización

### Cambiar el Application ID de Discord

El Application ID está definido en la constante `DISCORD_APP_ID` dentro de `src/lib.rs`:

```rust
const DISCORD_APP_ID: &str = "1579601450835775580";
```

Para usar tu propia aplicación de Discord Developer Portal, reemplaza ese valor por tu nuevo Client ID y vuelve a compilar el proyecto.

### Actualizar el ícono de la aplicación

Reemplaza el archivo `icons/icon.png` y vuelve a compilar (`cargo tauri build`). Para que el ícono se vea correctamente en la barra de tareas, el lanzador y la bandeja del sistema en Linux y Windows:

- Debe ser un archivo **PNG** cuadrado con relación de aspecto **1:1** (se recomienda `512x512` o `1024x1024`).
- Debe tener **fondo transparente** (canal alfa RGBA).
- Si necesitas regenerar múltiples tamaños para instaladores, puedes usar `cargo tauri icon ruta/a/tu-icono.png`.

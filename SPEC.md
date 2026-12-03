# SPEC.md — Hyperlock (100% Native Rust Architecture)

## 0. Contrato de Ejecución Autónoma (Reglas para el Agente)
Este documento es la especificación técnica y visual completa de **Hyperlock**. Al construir este proyecto, debes cumplir estrictamente estas reglas:

1. **Cero Tecnologías Web:** Prohibido usar Tauri, Electron, WebViews, HTML, CSS, JavaScript o Node.js. Toda la aplicación (lógica, interfaz gráfica en GPU y herramientas de sistema) debe estar escrita en **Rust puro**.
2. **Bucle de Verificación Obligatorio:** Tras implementar o modificar cualquier módulo, ejecuta en la terminal:
   - `cargo fmt --all --check`
   - `RUSTFLAGS="-D warnings" cargo check --workspace --tests`
   - `cargo test --workspace`
   - `RUSTFLAGS="-D warnings" cargo build --release --workspace`
   No avances al siguiente hito mientras existan errores de compilación, tests fallidos o advertencias sin resolver.
3. **Aislamiento Multiplataforma:** Toda llamada nativa de sistema operativo (Windows, macOS, Linux) debe residir exclusivamente en `crates/hyperlock-platform` detrás del *trait* `PlatformProvider` usando `#[cfg(target_os = "...")]`.
4. **Resiliencia y Seguridad (Zero-Panic):** Prohibido usar `.unwrap()` en rutas de ejecución de producción. Cualquier modificación al archivo `hosts` o al silencio de notificaciones del sistema operativo debe revertirse automáticamente mediante el *trait* `Drop` y captura de señales (`ctrlc`).

---

## 1. Visión del Producto y Modelo de Interacción

**Hyperlock** es una herramienta de escritorio multiplataforma (Windows, macOS, Linux) escrita en Rust nativo para cerebros con **TDAH**. Sigue un modelo de interacción minimalista de instrumento de escritorio:

- **Residencia Exclusiva en System Tray / Notification Area:** Hyperlock es una app residente exclusiva del System Tray / Notification Area (iconos ocultos junto al reloj) y **nunca** debe aparecer en el Dock ni en la barra de tareas (`skip_taskbar: true` en Windows/Linux y `ActivationPolicy::Accessory` en macOS).
- **Focus Bubble Unificado (Píldora Única `320 × 52 px`, sin saltos de tamaño):** Al hacer clic izquierdo en el icono de la bandeja se muestra u oculta el **Focus Bubble** fijo (`320 × 52 px`, `border_radius: 26.0`, `AlwaysOnTop` al fijar, sin bordes) anclado cerca del área de notificaciones. Mantiene siempre el mismo tamaño en `Idle` y en estados activos para evitar saltos en pantalla, con inicio/detención instantáneos (<16ms optimista) y `Stop` sujeto a la fricción del nivel activo.
- **Pantalla Grande de Configuración con Menú Lateral (`640 × 500 px`, Solo Ajustes):** La ventana grande cumple exclusivamente el rol de configurador (`Enfoque`, `Bloqueos`, `Apariencia`, `Acerca de y Actualizaciones`), sin controles operativos del temporizador activo.
- **Mecánicas TDAH:**
  - *Zero-Guilt Design:* Sin cuentas en la nube ni "rachas perdidas"; se registra energía invertida.
  - *Anti-Time-Blindness:* Barra periférica continua en GPU (`HorizonBar` de `3px`) que muta suavemente según fase (`Focus`, `FlowExtension`, `Paused`/`CircuitBreaker`, `Break`), permitiendo alternar `MM:SS` vs `MM` con clic directo.
  - *3 Niveles de Cerrojo:* Fricción progresiva (`L1`, `L2`, `L3`) tanto al interceptar distracciones como al detener una sesión activa.

---

## 2. Arquitectura del Cargo Workspace

```text
hyperlock/
├── SPEC.md
├── rust-toolchain.toml                 # channel = "stable"
├── Cargo.toml                          # Workspace root y dependencias compartidas
├── apps/
│   ├── hyperlock/                      # Binario GUI principal (iced::daemon + wgpu)
│   │   ├── Cargo.toml
│   │   ├── build.rs                    # Pipeline automático SVG/PNG → .ico/.icns/PNG/RGBA en OUT_DIR + winresource
│   │   ├── assets/
│   │   │   ├── icon.svg                # Logo oficial fuente (y tray.svg opcional para bandeja)
│   │   │   ├── hyperlock.ico           # Recurso ICO sincronizado para instalador Windows
│   │   │   └── fonts/
│   │   │       └── JetBrainsMono-Regular.ttf
│   │   └── src/
│   │       ├── main.rs                 # Arranque del daemon, panic hook, tray_icon_64.rgba (HiDPI + hyperlock.tray.v2), hotkeys y residente OS
│   │       ├── app.rs                  # Estado global UI, Update optimista/async y ciclo multi-ventana
│   │       ├── diagnostics.rs          # Log rotativo local (hyperlock.log), panic hook e Issue pre-rellenado
│   │       ├── i18n.rs                 # Localización ES/EN completa en memoria y detección de idioma del SO
│   │       ├── rules_io.rs             # Packs rápidos e importación/exportación .txt/.csv
│   │       ├── updater.rs              # Comprobación y descarga de GitHub Releases (ureq + semver)
│   │       ├── subscriptions.rs        # Streams async: timer 1s, watcher 500ms, tray, hotkeys
│   │       ├── theme.rs                # Tokens shadcn/ui Zinc, perfiles StatePalette, Rainbow y contraste dinámico
│   │       ├── ui/
│   │       │   ├── mod.rs
│   │       │   └── icons.rs            # Íconos vectoriales Lucide SVG teñidos dinámicamente
│   │       └── views/
│   │           ├── mod.rs
│   │           ├── bubble.rs           # Focus Bubble unificado (320x52 Idle, AwaitingDecision, Activo y aviso estricto)
│   │           ├── horizon_bar.rs      # Barra semántica Canvas GPU (3.0px sólido o gradiente Rainbow)
│   │           ├── configurator.rs     # Configurador lateral (640x500, sidebar 164px)
│   │           ├── friction.rs         # Cortina de Fricción (640x420, Niveles 1, 2 y 3)
│   │           └── braindump.rs        # Píldora flotante de captura rápida (480x64)
│   └── hyperlock-helper/               # Servicio Windows + CLI privilegiado para hosts
│       ├── Cargo.toml
│       └── src/
│           ├── main.rs                 # CLI (apply/restore/status/--service/--install-service/--uninstall-service)
│           ├── pipe.rs                 # Protocolo JSON Named Pipe y validación estricta de dominios
│           └── service.rs              # SCM Windows (HyperlockHelper) + Named Pipe SDDL en %ProgramData%\Hyperlock
├── crates/
│   ├── hyperlock-config/               # Persistencia SQLite y config.toml compatible (`LanguagePreference`, `EndOfFocusAction`, `StatePalette`, `strict_break_mode`)
│   ├── hyperlock-core/                 # Máquina de estados (`Focus`, `AwaitingDecision`, `FlowExtension`, `CircuitBreaker`, `ShortBreak`/`LongBreak`), descanso estricto, bloqueo y braindump
│   └── hyperlock-platform/             # Adaptadores nativos por SO
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs                  # Trait PlatformProvider, ServiceStatus, ChimeKind, OpenAppInfo, WorkArea
│           ├── chime.rs                # Síntesis PCM/WAV en memoria (44.1 kHz 16-bit mono, OnceLock)
│           ├── dnd.rs                  # Persistencia dnd-state.json y recuperación tras cierre forzado
│           ├── guard.rs                # ActiveLockGuard con omisión de listas vacías, Drop, Mutex y ctrlc
│           ├── pipe_client.rs          # Cliente Named Pipe \\.\pipe\hyperlock-helper y ShellExecuteExW
│           ├── windows.rs              # Core Audio, PlaySoundW, WinRT Toast silente, GetLastInputInfo, EnumWindows radar, servicio Windows y Win32/DWM
│           ├── macos.rs                # ActivationPolicy::Accessory + alert volume 0 + afplay/osascript + CGEventSource idle + System Events radar
│           └── linux.rs                # X11/Wayland radar + XScreenSaver idle + zbus Inhibit/Notify + pw-play/paplay/aplay
```

---

## 3. Sistema Visual y Especificación de Ventanas (`Iced` + `wgpu`)

### Estética: *shadcn/ui Zinc + Native Translucent Glass ("Show, Don't Tell")*
- **Ventanas sin marco y sin presencia en barra de tareas/Dock:** Todas las ventanas usan `decorations: false`, `transparent: true` (`iced::daemon::Appearance { background_color: Color::TRANSPARENT }`), `skip_taskbar: true` (Windows/Linux) y `ActivationPolicy::Accessory` (macOS). Sus íconos de ventana y bandeja se generan automáticamente desde `apps/hyperlock/assets/icon.svg` (y opcional `assets/tray.svg`) en `apps/hyperlock/build.rs` usando `resvg`/`usvg`/`tiny-skia`/`png`/`ico`/`icns` + `winresource` en Windows.
- **Materiales de cristal nativos (`window-vibrancy` + DWM):**
  - **Windows 11:** `DwmSetWindowAttribute` (`DWMWA_WINDOW_CORNER_PREFERENCE = 33`, `DWMWCP_ROUND = 2`) en las 4 ventanas y `apply_acrylic` calibrado por tema (`Some((250, 250, 250, 175))` en Light y `Some((9, 9, 11, 185))` en Dark, con fallback a `apply_mica`).
  - **macOS:** `window_vibrancy::apply_vibrancy(&window, NSVisualEffectMaterial::HudWindow, None, Some(16.0))`.
  - **Linux (X11/Wayland):** Superficie cristal Zinc translúcida con borde `1.0px` `Zinc-200`/`Zinc-800`.
- **Tipografía e Íconos (`apps/hyperlock/src/ui/icons.rs`):** `Font::DEFAULT` para toda la UI; `JetBrains Mono` reservada estrictamente para dígitos de tiempo (`25m`, `25:00`, `+04:12`) y el reto de Nivel 2. Íconos vectoriales estilo **Lucide** (`viewBox="0 0 24 24"`, `stroke-width="1.6"`) teñidos dinámicamente vía `svg::Style`. Sin ruido marrón ni `rodio`; los timbres de finalización se sintetizan en Rust puro en memoria.

### Tokens Cromáticos y Perfiles de Estado (`apps/hyperlock/src/theme.rs`)
- **Light / Warm Glass:** `Light` (`Zinc-50` `rgba(250, 250, 250, 0.78)`), `Paper` (crema cálida `rgba(249, 245, 235, 0.84)`, `#292524`).
- **Dark Glass:** `Nord` (ártico mate `rgba(46, 52, 64, 0.84)`), `Midnight` (azul cobalto profundo `rgba(11, 17, 32, 0.82)`), `Dark` (`Zinc-950` `rgba(9, 9, 11, 0.76)`).
- **Perfiles configurables (`StatePalette` en `hyperlock-config`, orden alineado `Focus → Corto → Largo → Hiperfoco`):**
  - `Standard` *(default)*: Focus `#0D9488`, Descanso corto `#10B981`, Descanso largo `#34D399`, Flow/Hiperfoco `#7C3AED`, Paused/CircuitBreaker `#D97706`.
  - `Heatmap`: Progresión ordenada rojo→verde hacia Hiperfoco: Focus `#EF4444` (Rojo), Descanso corto `#F97316` (Naranja), Descanso largo `#EAB308` (Amarillo), Hiperfoco/Flow `#22C55E` (Verde), Paused `#F59E0B`.
  - `Monochrome`: Escala neutra monotónica de 4 pasos adaptada al tema (Light: `#18181B` → `#52525B` → `#71717A` → `#A1A1AA`; Dark: `#71717A` → `#A1A1AA` → `#D4D4D8` → `#FAFAFA`) con contraste automático en *toggles*, botones y texto.
  - `Custom`: Lee `CustomStateColors { focus, flow, break_color, paused }` mediante `parse_hex_rgb`, cayendo al color `Standard` ante valores inválidos o incompletos. *(Variantes heredadas `TrafficLight` y `Rainbow` se preservan para compatibilidad con `config.toml` previos).*

### Especificación de las 4 Ventanas (`iced::daemon`)
1. **Focus Bubble (`views/bubble.rs` — Píldora Única `320 × 52 px`, `border_radius: 26.0`, `resizable: false`, `skip_taskbar: true`):**
   - *Posicionamiento:* Soporta 8 posiciones + `Auto` (`TopLeft`, `TopCenter`, `TopRight`, `MiddleLeft`, `MiddleRight`, `BottomLeft`, `BottomCenter`, `BottomRight`, `Auto`) calculadas vía `primary_work_area()`, con tamaño constante `320 × 52` entre `Idle`, `AwaitingDecision` y estados activos. Se oculta al perder foco si `is_pinned == false` o queda `AlwaysOnTop` si está fijado.
   - *Vista en `Idle` (`320 × 52 px`, padding `0 12px`):* Sin input de título ni dial circular.
     - *Izquierda:* Selector segmentado compacto de 3 íconos Lucide (`ShieldAlert`, `Lock`, `ShieldCheck`) con tooltip breve al hover y cambio de densidad en el borde exterior del Bubble.
     - *Centro:* Lectura tabular `JetBrains Mono` (`17px`: `25:00`, `25m` o `∞ Flow`); clic alterna `MM:SS` vs `MM` y rueda del mouse recorre presets rápidos (`5m`, `15m`, `25m`, `45m`, `Flow`).
     - *Derecha:* Botón circular (`30 × 30 px`) con triángulo `Play` sólido vectorial GPU de contraste garantizado (`contrast_fg(focus_accent)`) + íconos ghost `Pin` (`26 × 26 px`) y `Settings` (`26 × 26 px`, teñido en color de foco en reposo si hay actualización pendiente).
   - *Vista en `AwaitingDecision` (`320 × 52 px`, borde suavemente iluminado, controles siempre visibles sin requerir hover):*
     - Mantiene el bloqueo activo mientras el usuario decide (`AskInPill`), mostrando punto semántico + botón compacto `Descanso Xm` (`FinishToBreak` → libera bloqueos e inicia descanso corto o largo), botón secundario ghost `+ Flow` (`ContinueFlow` → `FlowExtension`) y botón discreto `×` (`Stop` → `Idle`). Si transcurren `3 min` (`180 s`) sin respuesta y existe actividad reciente de mouse/teclado (`< 15 s`), continúa automáticamente a **Hiperfoco (`FlowExtension`)**.
   - *Vista en Estado Activo (`320 × 52 px` — `Focus`, `FlowExtension`, `CircuitBreaker`, `ShortBreak`, `LongBreak`, `Paused`):*
     - *En reposo del cursor:* Punto semántico (`8px`) + ícono discreto (`Coffee` en descansos corto/largo con color diferenciado, cerrojo activo en enfoque/Flow) a la izquierda; tiempo tabular (`18px` `JetBrains Mono`) a la derecha; y `HorizonBar` (`3px`) pegada al borde inferior interno. Si `StrictBreakReset` ocurre en modo estricto, muestra durante `3 s` borde Ámbar y aviso breve `"Descanso reiniciado"` dentro de la misma píldora.
     - *Hover reveal (`mouse_area`):* En `Focus`: `+5m`, `Pause`/`Play`, `Stop`, `Pin`, `Settings`. En `FlowExtension` y `CircuitBreaker`: acción principal con ícono `Coffee` + `"Descanso"` (`FinishToBreak` encadenado al descanso corto/largo) junto a `Stop`, `Pin`, `Settings`. En `ShortBreak` / `LongBreak`: `Saltar` (`SkipForward` → `Idle`, salida de emergencia garantizada aun tras reinicios), `Pause`/`Play`, `Pin`, `Settings`.
2. **Configurator Window (`views/configurator.rs` — `640 × 500 px`, header `48px`, barra lateral `164px`, scrollbar `4px`, footer `44px`, `resizable: false`, `skip_taskbar: true`):**
   - *Rol estricto:* Cero controles operativos del temporizador. En la base fija de la barra lateral aparece una tarjeta persistente de actualización en vivo siempre que exista nueva versión o descarga pendiente (`Actualizar` / `Instalar ahora`) además de la píldora `"Nuevo"` en **Acerca de**. Footer: `"Restablecer"` a la izquierda e indicador `"Guardado automático"` / estado a la derecha.
   - *4 Paneles Laterales:*
     - **Enfoque:** Línea de tiempo proporcional interactiva (`Canvas`: `Enfoque`, `Descanso corto` en pasos `1, 5, 10, 15...`, `Descanso largo`, `Flow máx.`) con botón de restablecimiento rápido **Pomodoro (25/5/15)** (`apply_pomodoro_preset`) + tarjeta de comportamiento con selector segmentado **"Al terminar enfoque"** (`Preguntar` | `Descanso` | `Flow` vía `EndOfFocusAction`), switch **"Descanso estricto"** (*"Reinicia el descanso si usas el mouse o teclado tras 15 s"*), switch `Sonido al finalizar` con botón de altavoz (`Volume2`) para vista previa en vivo, switch `Notificación al finalizar` y switch `Mostrar segundos`.
     - **Bloqueos:** Tarjeta superior **Servicio de bloqueo web (sin UAC)** con estado en vivo (`Activo` / `Inactivo` / `No instalado`) y activación/desinstalación con un único UAC (`ShellExecuteExW`); selector `Bloqueados (L1/L2)` | `Permitidos (L3)`; tarjeta **Apps abiertas ahora** (`Actualizar` en segundo plano vía `list_open_windows()` + `+ Bloquear`/`+ Permitir` en un clic); **Packs rápidos** (*Redes sociales*, *Video y streaming*, *Noticias*, *Juegos*); **Importar / Exportar** listas `.txt`/`.csv` vía diálogo nativo `rfd`; alta manual (`Web | App`) y *Badges* removibles.
     - **Apariencia:** 6 *swatches* vivos en 2 filas ordenadas (`Sistema`, `Claro`, `Papel` / `Nord`, `Medianoche`, `Oscuro`), tarjeta **Color de estados** en lista vertical uniforme de ancho completo con 4 opciones (`Estándar`, `Heatmap`, `Monocromático`, `Personalizado`, manteniendo compatibilidad con variantes heredadas en `config.toml`) + editor de 4 filas hex con 6 muestras rápidas Tailwind cuando se elige `Personalizado`, grilla 3×3 de tarjetas con vista previa moderna del escritorio (`AnchorPreviewCanvas`: 4 esquinas, centros superior/inferior, laterales centrados y `Auto`) con switch **"Mantener siempre visible al iniciar"** (`always_on_top_by_default`) y captura de atajo (`"Capturar atajo"` / edición manual).
     - **Acerca de y Actualizaciones:** Logo oficial pre-escalado (`OUT_DIR/about_icon_80.rgba` vía `FilterQuality::Bicubic`, mostrado a `40 × 40` con filtro lineal), versión actual (`CARGO_PKG_VERSION`), compilación/licencia, tarjeta **Feedback y diagnóstico** (*Reportar fallo / Feedback* hacia GitHub Issue pre-rellenado con datos anonimizados + *Copiar diagnóstico*), accesos directos al explorador (`config.toml`, `hyperlock.db`, `~/Hyperlock/brain-dump.md`, `hyperlock.log`) y comprobador automático al iniciar + cada 4 h en GitHub Releases (`/releases/latest` con fallback `/releases?per_page=5` y web `expanded_assets` vía `ureq`, notificación nativa de escritorio al detectar nueva versión, y botón **Descargar e instalar** / **Instalar** que ejecuta el instalador del SO y cierra limpiamente la app). Tipografía del Configurator calibrada en `12–16 px`.
3. **Cortina de Fricción (`views/friction.rs` — `640 × 420 px`, `Level::AlwaysOnTop`, `skip_taskbar: true`, centrada):**
   - Activa tanto ante apps/sitios bloqueados como al pulsar `Stop` durante un bloqueo activo (`Focus`, `FlowExtension`, `CircuitBreaker`); aplica `L1` (10s + motivo), `L2` (40 caracteres sin caracteres ambiguos `0/O/1/I/l`, bloqueo de pegado y diagnóstico en vivo de coincidencia) o `L3` (180s).
4. **Brain Dump Modal (`views/braindump.rs` — `480 × 64 px`, `Level::AlwaysOnTop`, `skip_taskbar: true`, centrado):**
   - Guarda en `~/Hyperlock/brain-dump.md` al pulsar `Enter` y se cierra de inmediato.

---

## 4. Integración System Tray y Event Loop (`iced::daemon`)

1. **Comportamiento en System Tray / Notification Area (`tray-icon`):**
   - Al iniciar `hyperlock`, reside exclusivamente en el System Tray / Notification Area con `OUT_DIR/tray_icon_32.rgba` (generado desde `tray.svg` o `icon.svg`) y abre el **Focus Bubble** anclado cerca del área de notificaciones.
   - Hacer clic izquierdo en el icono de la bandeja muestra u oculta directamente el **Focus Bubble** (el menú contextual solo se abre con clic derecho), sin detener el temporizador ni los bloqueos.
   - Menú contextual del tray:
     - `toggle_bubble`: *"Mostrar / Minimizar Focus Bubble"*
     - `open_configurator`: *"Configurar Hyperlock..."*
     - `brain_dump`: *"Captura Rápida (Brain Dump)"*
     - `quit`: *"Salir y Restaurar Bloqueos"* (ejecuta restauración síncrona de `hosts` y silencio antes de cerrar).
2. **Watchers y Suscripciones (`subscriptions.rs`):**
   - *Timer Tick (`1000 ms`):* Avanza `TimerEngine` (`TimerCommand::Tick { idle_duration_ms }`), aplica `strict_break_mode` tras `strict_break_grace_secs` (15 s iniciales + 5 s cooldown) emitiendo `StrictBreakReset`, encadena ciclos de 4 bloques (`ShortBreak` en 1–3, `LongBreak` en 4) y dispara `ChimeKind` / notificaciones de forma asíncrona ante `FocusCompleted`, `CircuitBreakerReached` y `BreakCompleted`.
   - *Window Guard (`500 ms`):* Activo durante `Focus`, `AwaitingDecision`, `FlowExtension` y `CircuitBreaker`. Consulta `PlatformProvider::get_active_window()`, evalúa con `BlockerEngine` y, ante infracción, minimiza la ventana infractora y levanta la *Cortina de Fricción*.
   - *Global Hotkey (`global-hotkey`):* Escucha el atajo configurado (`Control+Shift+Space` por defecto) para abrir/enfocar `braindump.rs`.

---

## 5. Adaptadores de Sistema Operativo (`crates/hyperlock-platform`)

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveWindowInfo {
    pub app_name: String,
    pub window_title: String,
    pub process_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenAppInfo {
    pub app_name: String,
    pub window_title: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkArea {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ServiceStatus {
    Active,
    InstalledStopped,
    #[default]
    NotInstalled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChimeKind {
    FocusComplete,
    BreakComplete,
}

pub trait PlatformProvider: Send + Sync {
    fn get_active_window(&self) -> Option<ActiveWindowInfo>;
    fn idle_duration_ms(&self) -> Option<u64>;
    fn list_open_windows(&self) -> Vec<OpenAppInfo>;
    fn minimize_active_window(&self) -> Result<(), String>;
    fn set_do_not_disturb(&self, enabled: bool) -> Result<(), String>;
    fn recover_pending_dnd(&self) -> Result<(), String> {
        Ok(())
    }
    fn play_completion_chime(&self, kind: ChimeKind) -> Result<(), String>;
    fn send_completion_notification(&self, title: &str, body: &str) -> Result<(), String>;
    fn configure_resident_app(&self) -> Result<(), String>;
    fn apply_skip_taskbar(&self, window: &dyn raw_window_handle::HasWindowHandle) -> Result<(), String>;
    fn apply_rounded_corners(&self, window: &dyn raw_window_handle::HasWindowHandle) -> Result<(), String>;
    fn primary_work_area(&self) -> Option<WorkArea>;
    fn system_accent_color(&self) -> Option<(u8, u8, u8)>;
    fn web_blocker_service_status(&self) -> ServiceStatus;
    fn install_web_blocker_service(&self) -> Result<(), String>;
    fn uninstall_web_blocker_service(&self) -> Result<(), String>;
}
```
- **Windows (`windows.rs` + `chime.rs` + `dnd.rs` + `pipe_client.rs` + `hyperlock-helper`):** `active-win-pos-rs` + Win32 `GetForegroundWindow` / `ShowWindow(hwnd, SW_MINIMIZE)` + `GetLastInputInfo` (`GetTickCount().wrapping_sub(dwTime)`) para inactividad global sin privilegios + `SystemParametersInfoW(SPI_GETWORKAREA)` + `DwmSetWindowAttribute` (`DWMWCP_ROUND`) / `apply_acrylic` + `skip_taskbar: true`.
  - **Timbres propios sin `rodio` (`chime.rs` + `PlaySoundW`):** `chime.rs` sintetiza en Rust puro dos WAV PCM 16-bit mono a `44.1 kHz` cacheados con `OnceLock<Vec<u8>>` (`FocusComplete` ~650 ms de dos notas cálidas; `BreakComplete` ~380 ms tipo campana suave). En Windows se reproducen en memoria vía `PlaySoundW(..., SND_MEMORY | SND_ASYNC | SND_NODEFAULT)` sin `SND_SYSTEM`, sonando por la sesión propia de `hyperlock.exe` incluso mientras Core Audio silencia los sonidos del sistema. Las notificaciones visuales usan WinRT `ToastNotificationManager` con `<audio silent="true"/>`.
  - **Bloqueo Web sin UAC (Servicio `HyperlockHelper` + Named Pipe `\\.\pipe\hyperlock-helper`):** `hyperlock-helper.exe --install-service` copia el binario a `C:\ProgramData\Hyperlock\hyperlock-helper.exe` y registra el servicio `SERVICE_AUTO_START` en el SCM (`--service`). El servidor crea el *pipe* con SDDL `D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;IU)` para permitir comunicación sin elevar desde `hyperlock.exe`, acepta JSON por línea (`ping`, `apply`, `restore`), valida estrictamente cada dominio (`[a-z0-9.-]`, sin espacios/`#`/saltos de línea, máx. 253) y restaura `hosts` + `ipconfig /flushdns` ante `SERVICE_CONTROL_STOP` / `SERVICE_CONTROL_SHUTDOWN`. El cliente omite toda llamada si no hay dominios web efectivos, usa el *pipe* con timeout de `1500 ms` y solo recurre a `ShellExecuteExW("runas")` si el servicio no está instalado.
  - **Silencio oficial vía Windows Core Audio (`IAudioSessionManager2` + `ISimpleAudioVolume`):** Inicializa COM (`CoInitializeEx(..., COINIT_MULTITHREADED)` tolerando `RPC_E_CHANGED_MODE`), accede a `IMMDeviceEnumerator::GetDefaultAudioEndpoint(eRender, eMultimedia)`, enumera sesiones vía `GetSessionEnumerator`, ubica la sesión de sonidos del sistema con `IAudioSessionControl2::IsSystemSoundsSession() == S_OK`, guarda `GetMute()` en memoria y `%LocalAppData%\hyperlock\dnd-state.json`, y ejecuta `SetMute(true)` sin alterar música ni llamadas. Al desactivar o en `recover_pending_dnd()` al arranque, restaura `SetMute(prev_muted)` y elimina `dnd-state.json`.
  - **Radar de apps abiertas (`list_open_windows`):** `EnumWindows` filtrando `IsWindowVisible`, títulos no vacíos, excluyendo `WS_EX_TOOLWINDOW` y el proceso actual, resolviendo el ejecutable con `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` + `QueryFullProcessImageNameW` y deduplicando por app.
- **macOS (`macos.rs`):** `NSApplicationActivationPolicy::Accessory` (oculto del Dock) + `active-win-pos-rs` + `CGEventSourceSecondsSinceLastEventType` + `NSScreen.visibleFrame` + AppleScript (`System Events` para ocultar ventana frontal y listar apps regulares abiertas) + `afplay` sobre WAV cacheado + notificación silente vía `osascript` + silencio de alertas guardando/restaurando `alert volume` (`set volume alert volume 0`).
- **Linux (`linux.rs`):** `active-win-pos-rs` en X11 con respaldo D-Bus para Wayland (KWin / GNOME Shell), `x11rb` (`_NET_WM_STATE_SKIP_TASKBAR` / `_NET_WORKAREA` / `_NET_CLIENT_LIST` radar / `screensaver::query_info` para inactividad con fallback `None`), `pw-play`/`paplay`/`aplay` con fallback silencioso, y `zbus` hacia `org.freedesktop.Notifications` (`Inhibit` / `UnInhibit` + `Notify` con `suppress-sound: true`).
- **`ActiveLockGuard` y recuperación de `hosts`:** Omite el helper cuando no hay dominios web efectivos, serializa `activate`/`deactivate`, ejecuta I/O fuera del hilo de UI (`tokio::task::spawn_blocking`), realiza escritura atómica con `fsync` + reintentos ante bloqueos transitorios y limpia temporales huérfanos. Además de `Drop`, `Quit`, `ctrlc` y el inicio/parada del servicio `HyperlockHelper`, [`recover_orphaned_hosts_if_present`](crates/hyperlock-platform/src/guard.rs) detecta en el arranque cualquier bloque `# >>> HYPERLOCK-START` residual tras un cierre brusco o apagón y lo restaura automáticamente.

---

## 6. Distribución Multiplataforma y CI/CD (`.github/workflows/release.yml`)

El pipeline automatizado se dispara al crear tags `v*` (ej. `v0.2.0`) o manualmente con `workflow_dispatch`, con `RUSTFLAGS="-D warnings"` y caché `Swatinem/rust-cache@v2`:

1. **Exportación determinista de recursos (`apps/hyperlock/build.rs`):**
   - `winresource` permanece aislado en `[target.'cfg(windows)'.build-dependencies]` y protegido con `#[cfg(target_os = "windows")]` para permitir compilación limpia en Linux y macOS.
   - Si la variable `HYPERLOCK_EXPORT_ASSETS_DIR` está definida, `build.rs` exporta `hyperlock.ico`, `icon_256.png`, `icon_512.png` y `hyperlock.icns` a esa ruta para los pasos de empaquetado.
2. **Jobs por plataforma:**
   - **`windows` (`windows-latest`):** Ejecuta `cargo fmt --all --check`, `cargo test --workspace` y `cargo build --release --workspace`; compila el instalador Inno Setup (`Hyperlock-${VERSION}-windows-x64-setup.exe` vía `packaging/windows/hyperlock.iss`, usado por el auto-actualizador de la app) y empaqueta `hyperlock.exe`, `hyperlock-helper.exe`, `hyperlock.ico`, `LICENSE` y `README.md` en `hyperlock-${TAG}-windows-x86_64.zip`.
   - **`linux` (`ubuntu-latest`):** Instala cabeceras GTK3 / AppIndicator / X11 / Wayland / XScreenSaver / xdo / ALSA, valida tests + build `--release` y emite tanto `hyperlock-${TAG}-linux-x86_64.tar.gz` (con `install.sh`, `hyperlock.desktop` e ícono `512px`) como `hyperlock_${VERSION}_amd64.deb` (`dpkg-deb --build`).
   - **`macos` (`macos-latest`):** Compila `aarch64-apple-darwin` y `x86_64-apple-darwin`, construye los bundles `Hyperlock.app` (`CFBundleIdentifier: work.lexcard.hyperlock`, `LSUIElement: true`, firma ad-hoc `codesign --force --deep --sign -`) y genera `hyperlock-${TAG}-macos-aarch64.dmg` y `hyperlock-${TAG}-macos-x86_64.dmg` vía `hdiutil create`.
   - **`publish`:** Descarga los artefactos, calcula `SHA256SUMS.txt` y publica la Release en GitHub con `softprops/action-gh-release@v2` incluyendo instrucciones por SO (`xattr -cr /Applications/Hyperlock.app` en macOS).
3. **Sincronización con `updater.rs`:** `select_asset_for_target` selecciona automáticamente el instalador exacto según `std::env::consts::OS` y `std::env::consts::ARCH` (distinguiendo entre `.dmg` `aarch64` vs `x86_64`, `.deb` / `.tar.gz` en Linux y `.zip` / instaladores en Windows).
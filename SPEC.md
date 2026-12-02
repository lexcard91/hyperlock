# SPEC.md — Hyperlock (100% Native Rust Architecture)

## 0. Contrato de Ejecución Autónoma (Reglas para el Agente)
Este documento es la especificación técnica y visual completa de **Hyperlock**. Al construir este proyecto, debes cumplir estrictamente estas reglas:

1. **Cero Tecnologías Web:** Prohibido usar Tauri, Electron, WebViews, HTML, CSS, JavaScript o Node.js. Toda la aplicación (lógica, interfaz gráfica en GPU, audio procedural y herramientas de sistema) debe estar escrita en **Rust puro**.
2. **Bucle de Verificación Obligatorio:** Tras implementar o modificar cualquier módulo, ejecuta en la terminal:
   - `cargo fmt --all --check`
   - `cargo check --workspace`
   - `cargo test --workspace`
   No avances al siguiente hito mientras existan errores de compilación, tests fallidos o advertencias sin resolver.
3. **Aislamiento Multiplataforma:** Toda llamada nativa de sistema operativo (Windows, macOS, Linux) debe residir exclusivamente en `crates/hyperlock-platform` detrás del *trait* `PlatformProvider` usando `#[cfg(target_os = "...")]`.
4. **Resiliencia y Seguridad (Zero-Panic):** Prohibido usar `.unwrap()` en rutas de ejecución de producción. Cualquier modificación al archivo `hosts` o al modo *No Molestar* del sistema operativo debe revertirse automáticamente mediante el *trait* `Drop` y captura de señales (`ctrlc`).
5. **Ejecución Secuencial por Hitos:** Los Hitos 1 y 2 ya están implementados; ejecuta ahora el Hito 3 y luego el Hito 4.

---

## 1. Visión del Producto y Modelo de Interacción

**Hyperlock** es una herramienta de escritorio multiplataforma (Windows, macOS, Linux) escrita en Rust nativo para cerebros con **TDAH**. Sigue un modelo de interacción minimalista inspirado en *Muelle*:

- **Residencia Exclusiva en System Tray / Notification Area:** Hyperlock es una app residente exclusiva del System Tray / Notification Area (iconos ocultos junto al reloj) y **nunca** debe aparecer en el Dock ni en la barra de tareas (`skip_taskbar: true` en Windows/Linux y `ActivationPolicy::Accessory` en macOS).
- **Focus Bubble (Componente Vivo):** Al hacer clic izquierdo en el icono de la bandeja se muestra u oculta el **Focus Bubble** fijo (`340 x 176 px`, `AlwaysOnTop`, sin bordes) anclado cerca del área de notificaciones, donde se visualiza el Pomodoro, su barra de progreso, el nivel de cerrojo y controles mínimos de inicio/pausa. El botón minimizar (`—`) del Bubble lo oculta de vuelta a la bandeja sin detener el temporizador ni los bloqueos.
- **Pantalla Grande de Configuración (Solo Ajustes):** La ventana grande (`680 x 520 px`) cumple exclusivamente el rol de configurador (similar a *Settings* en Muelle): permite definir reglas de bloqueo, tiempos, ruido ambiental y atajos, pero **no** contiene controles operativos del temporizador activo.
- **Mecánicas TDAH:**
  - *Zero-Guilt Design:* Sin cuentas en la nube ni "rachas perdidas"; se registra energía invertida.
  - *Anti-Time-Blindness:* Barra periférica continua en GPU que muta suavemente de Ámbar (`Focus`) a Violeta (`FlowExtension`), permitiendo ocultar los segundos (`MM` vs `MM:SS`).
  - *3 Niveles de Cerrojo:* Fricción progresiva (`L1`, `L2`, `L3`) para frenar impulsos.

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
│   │   ├── assets/
│   │   │   └── fonts/
│   │   │       └── JetBrainsMono-Regular.ttf
│   │   └── src/
│   │       ├── main.rs                 # Arranque del daemon, tray, hotkeys y residente OS
│   │       ├── app.rs                  # Estado global UI, Update y ciclo multi-ventana
│   │       ├── subscriptions.rs        # Streams async: timer 1s, watcher 500ms, tray, hotkeys
│   │       ├── theme.rs                # Tokens shadcn/ui Zinc, cristal translúcido y estilos Iced
│   │       ├── audio.rs                # Fuente procedural de ruido marrón (rodio::Source)
│   │       ├── ui/
│   │       │   ├── mod.rs
│   │       │   └── icons.rs            # Íconos vectoriales Lucide SVG teñidos dinámicamente
│   │       └── views/
│   │           ├── mod.rs
│   │           ├── bubble.rs           # Focus Bubble adaptativo (348x172 Idle / 316x52 Activo)
│   │           ├── dial.rs             # Dial graduado Canvas interactivo (5m/15m/25m/45m/Flow)
│   │           ├── horizon_bar.rs      # Barra semántica Canvas GPU (3.0px)
│   │           ├── configurator.rs     # Configurador visual (460x540, sin controles operativos)
│   │           ├── friction.rs         # Cortina de Fricción (640x420, Niveles 1, 2 y 3)
│   │           └── braindump.rs        # Píldora flotante de captura rápida (480x64)
│   └── hyperlock-helper/               # Binario CLI privilegiado para /etc/hosts (Hito 2)
│       ├── Cargo.toml
│       └── src/
│           └── main.rs
├── crates/
│   ├── hyperlock-config/               # Persistencia SQLite y config.toml (Hito 1)
│   ├── hyperlock-core/                 # Máquina de estados, bloqueo y braindump (Hito 1)
│   └── hyperlock-platform/             # Adaptadores nativos por SO (Hito 3)
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs                  # Trait PlatformProvider, WorkArea y ActiveLockGuard
│           ├── guard.rs                # ActiveLockGuard con Drop y ctrlc
│           ├── windows.rs              # Win32 foreground/minimize/workarea + Focus Assist
│           ├── macos.rs                # ActivationPolicy::Accessory + AppleScript + Focus Mode
│           └── linux.rs                # X11 skip_taskbar/workarea + Wayland D-Bus + Inhibit
```

---

## 3. Sistema Visual y Especificación de Ventanas (`Iced` + `wgpu`)

### Estética: *shadcn/ui Zinc + Native Translucent Glass ("Show, Don't Tell")*
- **Ventanas sin marco y sin presencia en barra de tareas/Dock:** Todas las ventanas usan `decorations: false`, `transparent: true` (`iced::daemon::Appearance { background_color: Color::TRANSPARENT }`), `skip_taskbar: true` (Windows/Linux) y `ActivationPolicy::Accessory` (macOS).
- **Materiales de cristal nativos (`window-vibrancy` + DWM):**
  - **Windows 11:** `DwmSetWindowAttribute` (`DWMWA_WINDOW_CORNER_PREFERENCE = 33`, `DWMWCP_ROUND = 2`) en las 4 ventanas y `apply_acrylic` calibrado por tema (`Some((250, 250, 250, 175))` en Light y `Some((9, 9, 11, 185))` en Dark, con fallback a `apply_mica`).
  - **macOS:** `window_vibrancy::apply_vibrancy(&window, NSVisualEffectMaterial::HudWindow, None, Some(16.0))`.
  - **Linux (X11/Wayland):** Superficie cristal Zinc translúcida con borde `1.0px` `Zinc-200`/`Zinc-800`.
- **Tipografía e Íconos (`apps/hyperlock/src/ui/icons.rs`):** `Font::DEFAULT` para toda la UI; `JetBrains Mono` reservada estrictamente para dígitos de tiempo (`25m`, `25:00`, `+04:12`) y el reto de Nivel 2. Íconos vectoriales estilo **Lucide** (`viewBox="0 0 24 24"`, `stroke-width="1.6"`) teñidos dinámicamente vía `svg::Style`.

### Tokens Cromáticos (`apps/hyperlock/src/theme.rs`)
- **Light Glass:** Canvas `rgba(250, 250, 250, 0.78)` (`Zinc-50`), Card `rgba(255, 255, 255, 0.76)`, Muted `rgba(244, 244, 245, 0.85)` (`Zinc-100`), Border `rgba(228, 228, 231, 0.85)` (`Zinc-200`), Foreground `#09090B` (`Zinc-950`), Muted Foreground `#52525B` (`Zinc-600`), Primary `#18181B` (`Zinc-900`) / `#FAFAFA`.
- **Dark Glass:** Canvas `rgba(9, 9, 11, 0.76)` (`Zinc-950`), Card `rgba(24, 24, 27, 0.80)` (`Zinc-900`), Muted `rgba(39, 39, 42, 0.85)` (`Zinc-800`), Border `rgba(39, 39, 42, 0.90)` (`Zinc-800`), Foreground `#FAFAFA` (`Zinc-50`), Muted Foreground `#A1A1AA` (`Zinc-400`), Primary `#FAFAFA` (`Zinc-50`) / `#09090B`.
- **Colores Semánticos Exclusivos (estados activos del motor):**
  - `Focus`: `#0D9488` (Teal) · `FlowExtension`: `#7C3AED` (Violet) · `ShortBreak`/`LongBreak`: `#10B981` (Emerald) · `Paused`/`CircuitBreaker`: `#D97706` (Amber) · `Friction`/`Destructive`: `#DC2626` (Red).

### Especificación de las 4 Ventanas (`iced::daemon`)
1. **Focus Bubble (`views/bubble.rs` + `views/dial.rs` — Adaptativo: `348 × 172 px` en `Idle` → píldora periférica `316 × 52 px` en estado activo, `resizable: false`, `skip_taskbar: true`):**
   - *Posicionamiento y re-anclaje:* Soporta `BubbleAnchor` (`Auto`, `TopLeft`, `TopRight`, `BottomLeft`, `BottomRight`) recalculado vía `primary_work_area()` en cada cambio de tamaño (`348×172` ↔ `316×52`). Se oculta al perder foco si `is_pinned == false` o queda `AlwaysOnTop` si está fijado.
   - *Vista en `Idle` (`348 × 172 px`, padding `16px`, `border_radius: 16.0`):* Cero textos instructivos o párrafos explicativos.
     - *Fila 1 (`28px`):* Input inline sin borde en reposo (`"¿En qué vas a trabajar?"`, `13px`) + 3 botones ghost icon (`26×26px`: `Volume2`/`VolumeX`, `Pin`/`PinOff`, `Settings`).
     - *Fila 2 (`96px`, 2 columnas, gap `16px`):* Izquierda: **Dial Graduado interactivo** (`96×96px` en `Canvas`) con rueda del mouse y clic directo para recorrer `5m → 15m → 25m → 45m → Flow`. Derecha: selector segmentado `shadcn` (`34px`: `Suave` con `ShieldAlert`, `Firme` con `Lock`, `Bóveda` con `ShieldCheck`; incrementa el contraste del borde exterior del Bubble al subir de nivel) + botón Primary (`40px`, `Play` + `"Iniciar"`).
   - *Vista en estado activo (`316 × 52 px`, `border_radius: 26.0` — `Focus`, `FlowExtension`, `CircuitBreaker`, `ShortBreak`, `LongBreak`, `Paused`):*
     - *Píldora ambiental con Hover Reveal:* En reposo muestra punto semántico (`8px`) + título truncado (`"Descanso"` en breaks) + reloj tabular (`16px` `JetBrains Mono`) + `HorizonBar` (`3px` pegada al borde inferior). Al pasar el cursor revela `+5m` (Focus/Flow), `Pause`/`Play` (o `SkipForward` en breaks) y `Pin`.
2. **Configurator Window (`views/configurator.rs` — `460 × 540 px`, header fijo `52px`, scroll `4px`, footer fijo `44px`, `resizable: false`, `skip_taskbar: true`):**
   - *Rol estricto:* Cero controles operativos del temporizador. Footer minimalista: ghost `"Restablecer"` a la izquierda e indicador `"Guardado"` a la derecha (sin botón `"Listo"`).
   - *4 Secciones Visuales:*
     - **Línea de Tiempo Proporcional (`Canvas`):** Barra interactiva con `Enfoque` (Teal), `Descanso corto` (Emerald), `Descanso largo` (Emerald suave) y `Flow máx.` (Violeta), seleccionable por clic y ajustable con rueda o mini-barra `- valor +`.
     - **Anclaje y Apariencia (2 columnas):** Izquierda: silueta de monitor (`Canvas`) con 4 nodos clicables en las esquinas (`TopLeft`, `TopRight`, `BottomLeft`, `BottomRight`) + botón `Auto`. Derecha: 3 *swatches* visuales clicables (`Sistema`, `Claro`, `Oscuro`).
     - **Comportamiento y Audio (`shadcn` Card con divisores `1px`):** Switches `36×20px` sin texto interno para *Flow automático* y *Mostrar segundos*, slider de ruido marrón y botón interactivo `"Capturar atajo"`.
     - **Reglas de Bloqueo (`shadcn` Card):** Toggle `Bloqueados (L1/L2)` | `Permitidos (L3)`, input rápido con toggle `Web | App` + `+` y *Badges* removibles (`youtube.com ×`, `discord ×`).
3. **Cortina de Fricción (`views/friction.rs` — `640 × 420 px`, `Level::AlwaysOnTop`, `skip_taskbar: true`, centrada):**
   - Tokens `shadcn` Zinc e íconos Lucide; destaca visualmente la intención de la sesión y el tiempo restante sobre el reto de `L1` (10s + motivo), `L2` (40 caracteres sin pegar) o `L3` (180s).
4. **Brain Dump Modal (`views/braindump.rs` — `480 × 64 px`, `Level::AlwaysOnTop`, `skip_taskbar: true`, centrado):**
   - Tokens `shadcn` Zinc e ícono Lucide `Plus`. Guarda en `~/Hyperlock/brain-dump.md` al pulsar `Enter` y se cierra de inmediato.

---

## 4. Integración System Tray y Event Loop (`iced::daemon`)

1. **Comportamiento en System Tray / Notification Area (`tray-icon`):**
   - Al iniciar `hyperlock`, reside exclusivamente en el System Tray / Notification Area (sin aparecer en el Dock ni en la barra de tareas) y abre el **Focus Bubble** anclado cerca del área de notificaciones.
   - Hacer clic izquierdo en el icono de la bandeja muestra u oculta directamente el **Focus Bubble** (el menú contextual solo se abre con clic derecho), sin detener el temporizador ni los bloqueos.
   - Menú contextual del tray:
     - `toggle_bubble`: *"Mostrar / Minimizar Focus Bubble"*
     - `open_configurator`: *"Configurar Hyperlock..."*
     - `brain_dump`: *"Captura Rápida (Brain Dump)"*
     - `quit`: *"Salir y Restaurar Bloqueos"* (ejecuta restauración de `hosts` y DND antes de cerrar).
2. **Watchers y Suscripciones (`subscriptions.rs`):**
   - *Timer Tick (`1000 ms`):* Avanza `TimerEngine` en `hyperlock-core`.
   - *Window Guard (`500 ms`):* Activo durante `Focus`, `FlowExtension` y `CircuitBreaker`. Consulta `PlatformProvider::get_active_window()`, evalúa con `BlockerEngine` y, ante infracción, minimiza la ventana infractora y levanta la *Cortina de Fricción*.
   - *Global Hotkey (`global-hotkey`):* Escucha `Ctrl+Shift+Space` para abrir/enfocar `braindump.rs`.

---

## 5. Adaptadores de Sistema Operativo (`crates/hyperlock-platform`)

```rust
#[derive(Debug, Clone)]
pub struct ActiveWindowInfo {
    pub app_name: String,
    pub window_title: String,
    pub process_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkArea {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

pub trait PlatformProvider: Send + Sync {
    fn get_active_window(&self) -> Option<ActiveWindowInfo>;
    fn minimize_active_window(&self) -> Result<(), String>;
    fn set_do_not_disturb(&self, enabled: bool) -> Result<(), String>;
    fn recover_pending_dnd(&self) -> Result<(), String> {
        Ok(())
    }
    fn configure_resident_app(&self) -> Result<(), String>;
    fn apply_skip_taskbar(&self, window: &dyn raw_window_handle::HasWindowHandle) -> Result<(), String>;
    fn primary_work_area(&self) -> Option<WorkArea>;
}
```
- **Windows (`windows.rs` + `dnd.rs`):** `active-win-pos-rs` + Win32 `GetForegroundWindow` / `ShowWindow(hwnd, SW_MINIMIZE)` + `SystemParametersInfoW(SPI_GETWORKAREA)` + `DwmSetWindowAttribute` (`DWMWCP_ROUND`) / `apply_acrylic` + `skip_taskbar: true`. El modo **Do Not Disturb** usa estrategia en dos capas con estado previo guardado en memoria y `%LocalAppData%\hyperlock\dnd-state.json`: Capa 1 vía WNF (`ntdll.dll`: `NtQueryWnfStateData` / `NtUpdateWnfStateData` sobre `WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED`, perfil `2` o `1` con verificación) y Capa 2 vía Registro (`HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\PushNotifications\ToastEnabled = 0` + `SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, ..., SMTO_ABORTIFHUNG, 500)`). Al iniciar, `recover_pending_dnd()` restaura cualquier estado pendiente tras un cierre forzado.
- **macOS (`macos.rs`):** `NSApplicationActivationPolicy::Accessory` (oculto del Dock) + `active-win-pos-rs` + `NSScreen.visibleFrame` + AppleScript (`System Events` para ocultar ventana frontal y activar *Focus*).
- **Linux (`linux.rs`):** `active-win-pos-rs` en X11 con respaldo D-Bus para Wayland (KWin / GNOME Shell), `x11rb` (`_NET_WM_STATE_SKIP_TASKBAR` / `_NET_WORKAREA`), y `zbus` hacia `org.freedesktop.Notifications` (`Inhibit` / `UnInhibit`).
- **`ActiveLockGuard`:** Serializa `activate`/`deactivate`, se ejecuta fuera del hilo de UI (`tokio::task::spawn_blocking`) en las transiciones normales e implementa `Drop`, `Quit` síncrono y `ctrlc::set_handler` para garantizar `hyperlock-helper restore` y `set_do_not_disturb(false)` ante cualquier cierre inesperado.

---

## 6. Audio Procedural (`apps/hyperlock/src/audio.rs`)

Implementar `BrownNoiseSource` (`rodio::Source`, `channels = 1`, `sample_rate = 44_100`) generando ruido marrón filtrado (`state = (state + 0.02 * white) / 1.02`, escalado y acotado a `[-1.0, 1.0]`) con rampa de volumen suave de `150 ms` al activar/desactivar.

---

## 7. Plan de Ejecución Pendiente (Hitos 3 y 4)

### Hito 3: Capa de Sistema Operativo (`crates/hyperlock-platform`)
- **Tareas:**
  1. Implementar `PlatformProvider` para Windows, macOS y Linux detrás de `#[cfg(target_os = "...")]`, incluyendo `configure_resident_app` (`ActivationPolicy::Accessory`), `apply_skip_taskbar` y `primary_work_area`.
  2. Implementar `ActiveLockGuard` con `Drop` y captura de señales `ctrlc` para garantizar la restauración de `hosts` y notificaciones.
- **Criterio de Aceptación:** `cargo fmt --all --check`, `cargo check --workspace` y `cargo test --workspace` pasan en verde sin advertencias.

### Hito 4: Interfaz Nativa Tray + Focus Bubble + Configurator (`apps/hyperlock`)
- **Tareas:**
  1. Implementar `theme.rs`, `audio.rs` (`BrownNoiseSource`) y `subscriptions.rs` (timer `1s`, watcher `500ms`, `tray-icon` y `global-hotkey`).
  2. Construir el **Focus Bubble** fijo y minimizable (`views/bubble.rs` + `views/horizon_bar.rs`), la **Pantalla Grande de Configuración** (`views/configurator.rs`, estrictamente solo ajustes), la **Cortina de Fricción** (`views/friction.rs`) y el **Brain Dump** (`views/braindump.rs`), aplicando `window-vibrancy` y `skip_taskbar: true`.
  3. Conectar la persistencia con `hyperlock-config`, las transiciones con `hyperlock-core` y la invocación a `hyperlock-helper`.
- **Criterio de Aceptación:** `cargo fmt --all --check`, `cargo test --workspace` y `cargo build --release --workspace` compilan limpios generando `hyperlock` y `hyperlock-helper`.
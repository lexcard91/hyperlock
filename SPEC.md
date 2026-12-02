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
│   │       ├── theme.rs                # Paleta RGBA cristal, bordes hairline 1px y estilos Iced
│   │       ├── audio.rs                # Fuente procedural de ruido marrón (rodio::Source)
│   │       └── views/
│   │           ├── mod.rs
│   │           ├── bubble.rs           # Focus Bubble fijo minimizable (340x184, AlwaysOnTop)
│   │           ├── horizon_bar.rs      # Widget Canvas GPU anti-ceguera al tiempo
│   │           ├── configurator.rs     # Pantalla grande solo para configuración (680x520)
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

### Estética: *Frosted Glass Notification Bubble*
- **Ventanas sin marco y sin presencia en barra de tareas/Dock:** Todas las ventanas usan `decorations: false`, `transparent: true` y `skip_taskbar: true` (en Windows/Linux), junto con `ActivationPolicy::Accessory` en macOS.
- **Materiales de cristal nativos (`window-vibrancy`):**
  - **Windows 11:** `window_vibrancy::apply_acrylic(&window, Some((11, 12, 14, 220)))` (con fallback a `apply_mica`).
  - **macOS:** `window_vibrancy::apply_vibrancy(&window, NSVisualEffectMaterial::HudWindow, None, Some(16.0))`.
  - **Linux (X11/Wayland):** Superficie oscura translúcida `rgba(11, 12, 14, 0.90)` con borde especular de `1.0px` para garantizar legibilidad sobre cualquier fondo.
- **Tipografía:** `JetBrains Mono` embebida (`include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf")`) con espaciado tabular estricto.

### Tokens Cromáticos (`apps/hyperlock/src/theme.rs`)
- **Canvas Cristal Principal:** `Color::from_rgba8(11, 12, 14, 0.88)` (`#0B0C0E`)
- **Superficie Elevada / Tarjetas:** `Color::from_rgba8(22, 25, 31, 0.92)` (`#16191F`)
- **Borde Hairline (1px):** `Color::from_rgba8(255, 255, 255, 0.12)`
- **Texto Primario:** `Color::from_rgb8(243, 244, 246)` (`#F3F4F6`)
- **Texto Secundario / Muted:** `Color::from_rgb8(139, 146, 165)` (`#8B92A5`)
- **Acento — Enfoque Activo:** `Color::from_rgb8(245, 158, 11)` (`#F59E0B` — Ámbar fósforo)
- **Acento — Flow Extension:** `Color::from_rgb8(139, 92, 246)` (`#8B5CF6` — Violeta profundo)
- **Acento — Descanso:** `Color::from_rgb8(16, 185, 129)` (`#10B981` — Verde salvia)
- **Acento — Fricción / Bloqueo:** `Color::from_rgb8(239, 68, 68)` (`#EF4444` — Carmesí señal)

### Especificación de las 4 Ventanas (`iced::daemon`)
1. **Focus Bubble (`views/bubble.rs` — Adaptativo: `340 x 196 px` en `Idle` → píldora ambiental `340 x 58 px` en sesión activa, `resizable: false`, `skip_taskbar: true`):**
   - *Posicionamiento:* Caja fija anclada cerca del área de notificaciones (esquina inferior derecha en Windows/Linux o superior derecha en macOS, o `Auto`/`Abajo`/`Arriba`), con arrastre libre desde el título o la zona vacía del header. Por defecto oculta el Bubble al perder el foco (`is_pinned == false`), o permanece fijada (`AlwaysOnTop`) al activar el botón Pin.
   - *Vista en `Idle` (`340 x 196 px`):*
     - *Header:* Punto de estado + selector rápido de duración/modo (`5m`, `25m`, `45m`, `Flow`) + botones vectoriales sin borde (`Audio`, `Pin`, `Ajustes`).
     - *Anclaje de tarea:* Input limpio (*"¿En qué vas a trabajar?"*) acompañado debajo por chips clicables con las últimas 2 tareas distintas guardadas en SQLite para iniciar con un toque.
     - *Nivel de bloqueo y CTA:* Selector segmentado `Suave | Firme | Bóveda` + botón primario `Iniciar` con color de acento del sistema, y una única línea descriptiva dinámica debajo explicando el modo seleccionado.
   - *Vista en estado activo (`340 x 58 px` — `Focus`, `FlowExtension`, `CircuitBreaker`, `ShortBreak`, `LongBreak` o `Paused`):*
     - *Línea única ambiental:* Punto de color por estado (verde/esmeralda en `Focus`, violeta en `Flow`, ámbar en pausa, rojo en `CircuitBreaker`), título truncado de la tarea, reloj tabular (`JetBrains Mono`), botón `+5m` para extender al vuelo (o `Pausa` en `CircuitBreaker`), botón vectorial `Pausa/Reanudar`, `Pin` y `Stop`.
     - *Horizon Bar (`6.0px` de alto, `radius: 3.0`):* Barra continua de progreso GPU debajo de la línea principal.
2. **Configurator Window (`views/configurator.rs` — `460 x 500 px`, vista única compacta con scroll, `resizable: false`, `skip_taskbar: true`):**
   - *Rol estricto:* Pantalla compacta **exclusiva para configuración** en una sola vista con scroll suave (sin barra lateral ni pestañas vacías). **Prohibido** incluir controles operativos del temporizador activo.
   - *Secciones:*
     - **Ciclos y tiempos:** Steppers de duración de enfoque, descansos corto/largo, límite de *Circuit Breaker*, y switches visuales `ON / OFF` para *Flow automático* y *Mostrar segundos (`MM:SS`)*.
     - **Apariencia y audio:** Selector de tema (`Sistema`, `Claro`, `Oscuro`), anclaje compacto (`Auto`, `Abajo`, `Arriba`), modo inicial (`Suave`, `Firme`, `Bóveda`), volumen de ruido marrón y botón interactivo **"Capturar atajo"** para escuchar la combinación de teclado del *Brain Dump* (con opción de edición manual).
     - **Reglas de bloqueo:** Gestión CRUD en `hyperlock.db` de dominios (`DOM`) y procesos/apps (`APP`) en `Blacklist` o `Allowlist`.
   - *Pie de ventana:* Botón discreto **"Restablecer valores por defecto"** a la izquierda y botón **"Listo"** a la derecha.
3. **Cortina de Fricción (`views/friction.rs` — `640 x 420 px`, `Level::AlwaysOnTop`, `skip_taskbar: true`, centrada):**
   - Aparece únicamente cuando el *watcher* detecta una app restringida en primer plano, mostrando el reto de `L1` (10s + motivo), `L2` (40 caracteres sin pegar) o `L3` (espera de 180s).
4. **Brain Dump Modal (`views/braindump.rs` — `480 x 64 px`, `Level::AlwaysOnTop`, `skip_taskbar: true`, centrado):**
   - Invocado por el atajo global configurado (`Control+Shift+Space` por defecto) o desde el menú de la bandeja. Guarda en `~/Hyperlock/brain-dump.md` al pulsar `Enter` y se cierra de inmediato.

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
    fn configure_resident_app(&self) -> Result<(), String>;
    fn apply_skip_taskbar(&self, window: &dyn raw_window_handle::HasWindowHandle) -> Result<(), String>;
    fn primary_work_area(&self) -> Option<WorkArea>;
}
```
- **Windows (`windows.rs`):** `active-win-pos-rs` + Win32 `GetForegroundWindow` / `ShowWindow(hwnd, SW_MINIMIZE)` + `SystemParametersInfoW(SPI_GETWORKAREA)` + *Focus Assist* + `skip_taskbar: true`.
- **macOS (`macos.rs`):** `NSApplicationActivationPolicy::Accessory` (oculto del Dock) + `active-win-pos-rs` + `NSScreen.visibleFrame` + AppleScript (`System Events` para ocultar ventana frontal y activar *Focus*).
- **Linux (`linux.rs`):** `active-win-pos-rs` en X11 con respaldo D-Bus para Wayland (KWin / GNOME Shell), `x11rb` (`_NET_WM_STATE_SKIP_TASKBAR` / `_NET_WORKAREA`), y `zbus` hacia `org.freedesktop.Notifications` (`Inhibit` / `UnInhibit`).
- **`ActiveLockGuard`:** Implementa `Drop` y `ctrlc::set_handler` para invocar `hyperlock-helper restore` y `set_do_not_disturb(false)` ante cualquier cierre inesperado.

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
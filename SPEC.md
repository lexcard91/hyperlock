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
- **Canvas Cristal:** *Light Glass* `rgba(247, 248, 250, 0.80)` (borde `rgba(0, 0, 0, 0.08)`); *Dark Glass* `rgba(20, 22, 26, 0.78)` (borde `rgba(255, 255, 255, 0.10)`).
- **Superficies Internas (Inset Grouped Cards) y Divisores:** *Light* `rgba(255, 255, 255, 0.72)` con divisores `1px` `rgba(0, 0, 0, 0.06)`; *Dark* `rgba(255, 255, 255, 0.05)` con divisores `1px` `rgba(255, 255, 255, 0.07)`.
- **Botón Primario (Tinta Carbón / Marfil):** *Light* `#14161A` fondo / `#FFFFFF` contenido; *Dark* `#F4F4F5` fondo / `#111318` contenido.
- **Texto Primario y Secundario:** *Light* `#14161A` / `#525866`; *Dark* `#F4F4F5` / `#A1A1AA`.
- **Estados Semánticos Exclusivos:** Focus `#0D9488` (teal), Flow `#7C3AED` (violeta), Pausa/CircuitBreaker `#D97706` (ámbar), Bloqueo `#DC2626` (rojo).

### Especificación de las 4 Ventanas (`iced::daemon`)
1. **Focus Bubble (`views/bubble.rs` — Adaptativo: `328 x 216 px` en `Idle` → píldora ambiental `316 x 56 px` en sesión activa, `resizable: false`, `skip_taskbar: true`):**
   - *Posicionamiento:* Caja fija anclada cerca del área de notificaciones (esquina inferior derecha en Windows/Linux o superior derecha en macOS, o `Auto`/`Abajo`/`Arriba`), con arrastre libre. Por defecto se oculta al perder foco (`is_pinned == false`), o permanece fijada (`AlwaysOnTop`) al activar Pin.
   - *Vista en `Idle` (`328 x 216 px`, padding `16px`, `border_radius: 16.0`):*
     - *Fila 1 (Header `28px`):* Input de tarea inline sin borde ni fondo en reposo (`"¿En qué vas a trabajar?"`, `13px`, fondo sutil solo en hover/focus) a la izquierda; íconos vectoriales sin caja (`Audio`, `Pin`, `Ajustes`, `15px`) a la derecha.
     - *Fila 2 (Zona Héroe):* A la izquierda, reloj protagonista en `38px` (`JetBrains Mono`: `25:00` / `25m` según `show_seconds`, o `∞ Flow`) con los 4 selectores compactos `5m · 25m · 45m · Flow` (`11px`, sin bordes) debajo. A la derecha, botón circular `44x44px` (`radius: 22.0`) en Tinta Carbón / Marfil con ícono `▶`.
     - *Fila 3 (Escudo de bloqueo):* Divisor hairline `1px` + segmented control de ancho completo (`Suave | Firme | Bóveda`, altura `30px`) + una línea descriptiva de `11px` debajo.
   - *Vista en estado activo (`316 x 56 px` — `Focus`, `FlowExtension`, `Paused`, `CircuitBreaker`, `ShortBreak`, `LongBreak`):*
     - *Línea única compacta (`padding 10px 14px`):* Punto semántico (`8px`) + título truncado (`12px`) + reloj tabular (`18px`, `JetBrains Mono`) + botón ghost `+5m` (`11px`) + botón circular compacto `Pausa/Play` (`28x28px`) + `Pin`.
     - *Horizon Bar (`3.0px` de alto):* Barra continua pegada de extremo a extremo al borde inferior interno usando el color semántico del estado.
2. **Configurator Window (`views/configurator.rs` — `430 x 520 px`, *Inset Grouped Cards* con scroll ultradelgado de `4px`, `resizable: false`, `skip_taskbar: true`):**
   - *Rol estricto:* Pantalla compacta **exclusiva para configuración** sin botones operativos del temporizador activo.
   - *Secciones:*
     - **Ciclos y tiempos:** Grilla `2 x 2` (`spacing 10px`) con tarjetas compactas: etiqueta (`11px`), número centrado (`20px`, `JetBrains Mono`) y botones circulares `-` / `+` (`24x24px`).
     - **Comportamiento:** Tarjeta única agrupada con divisor `1px` para *Flow automático* y *Mostrar segundos*, con switches minimalistas sin texto (`36x20px`) y pulgar blanco circular.
     - **Apariencia y audio:** Tarjeta única con divisores `1px` para tema (`Sistema`, `Claro`, `Oscuro`), anclaje (`Auto`, `Abajo`, `Arriba`), modo inicial, volumen de ruido marrón y captura interactiva del atajo de *Brain Dump*.
     - **Reglas de bloqueo:** Tarjeta única con divisores `1px` para reglas `DOM`/`APP` en `Blacklist` o `Allowlist`.
   - *Pie de ventana:* Botón ghost **"Restablecer valores"** a la izquierda y texto discreto **"Guardado automático"** a la derecha.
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
# SPEC.md — Hyperlock (100% Native Rust Architecture)

## 0. Autonomous Execution Contract
This document defines the complete technical and visual specification of **Hyperlock**. Every change in this repository must adhere strictly to these rules:

1. **Zero Web Technologies:** No Tauri, Electron, WebViews, HTML, CSS, JavaScript, or Node.js. All application logic, GPU-rendered UI, and OS integrations must be written in **pure Rust**.
2. **Mandatory Verification Loop:** After implementing or modifying any module, run in the terminal:
   - `cargo fmt --all --check`
   - `RUSTFLAGS="-D warnings" cargo check --workspace --tests`
   - `cargo test --workspace`
   - `RUSTFLAGS="-D warnings" cargo build --release --workspace`
   Do not move forward while compilation errors, failing tests, or compiler warnings exist.
3. **Cross-Platform Isolation:** All OS-specific calls (Windows, macOS, Linux) must reside exclusively inside `crates/hyperlock-platform` behind the `PlatformProvider` trait using `#[cfg(target_os = "...")]`.
4. **Resilience & Safety (Zero-Panic):** Zero `.unwrap()` calls in production execution paths. Any mutation to the `hosts` file or OS notification mute state must revert cleanly via the `Drop` trait and signal handlers (`ctrlc`).

---

## 1. Product Vision & Interaction Model

**Hyperlock** is a cross-platform desktop tool (Windows, macOS, Linux) written in native Rust for **ADHD** minds. It follows a minimalist desktop-instrument interaction model:

- **Exclusive System Tray / Notification Area Residence:** Hyperlock lives exclusively in the System Tray / Notification Area next to the clock and must **never** appear in the Dock or taskbar (`skip_taskbar: true` on Windows/Linux and `ActivationPolicy::Accessory` on macOS).
- **Unified Focus Bubble (`320 × 52 px`, zero layout jumps):** Left-clicking the tray icon shows or hides the fixed **Focus Bubble** (`320 × 52 px`, `border_radius: 8.0`, `AlwaysOnTop` when pinned, borderless) anchored near the notification area. It maintains the exact same dimensions across `Idle` and active states to avoid screen jumps, with optimistic `<16 ms` start/stop transitions and `Stop` protected by the active lock level's friction curtain.
- **Standalone Settings Window (`640 × 500 px`, Settings Only):** The larger window serves strictly as the configurator (`Focus`, `Blocking`, `Appearance`, `Integrations`, `About`), without active timer playback controls.
- **ADHD Mechanics:**
  - *Zero-Guilt Design:* No cloud accounts and no "broken streaks"; energy invested is recorded locally.
  - *Anti-Time-Blindness:* Continuous GPU-rendered peripheral bar (`HorizonBar`, `3px`) that shifts colors smoothly by phase (`Focus`, `FlowExtension`, `Paused`/`CircuitBreaker`, `Break`), with click-to-toggle `MM:SS` vs `MM`.
  - *3 Lock Levels:* Progressive friction (`L1`, `L2`, `L3`) triggered both when opening blocked distractions and when attempting to stop an active session.

---

## 2. Cargo Workspace Architecture

```text
hyperlock/
├── SPEC.md
├── rust-toolchain.toml                 # channel = "stable"
├── Cargo.toml                          # Workspace root and shared dependencies
├── apps/
│   ├── hyperlock/                      # Main GUI binary (iced::daemon + wgpu)
│   │   ├── Cargo.toml
│   │   ├── build.rs                    # Automatic SVG/PNG → .ico/.icns/PNG/RGBA pipeline in OUT_DIR + winresource
│   │   ├── assets/
│   │   │   ├── icon.svg                # Official source logo (and optional tray.svg for tray icon)
│   │   │   ├── hyperlock.ico           # Synced ICO resource for Windows binary & installer
│   │   │   └── fonts/
│   │   │       └── JetBrainsMono-Regular.ttf
│   │   └── src/
│   │       ├── main.rs                 # Daemon startup, panic hook, tray_icon_64.rgba (HiDPI + hyperlock.tray.v2), hotkeys & OS residence
│   │       ├── app.rs                  # Global UI state, optimistic/async updates & multi-window lifecycle
│   │       ├── diagnostics.rs          # Local rotating log (hyperlock.log), panic hook & pre-filled GitHub Issue
│   │       ├── i18n.rs                 # In-memory ES/EN localization and OS language detection
│   │       ├── mqtt.rs                 # Bidirectional rumqttc bridge, LWT availability & Home Assistant Auto-Discovery
│   │       ├── rules_io.rs             # Quick Packs and .txt/.csv import/export
│   │       ├── updater.rs              # GitHub Releases check and download (ureq + semver)
│   │       ├── webhooks.rs             # Non-blocking async HTTP POST WebhookSink (ureq + native-tls, 3s timeout)
│   │       ├── subscriptions.rs        # Async streams: 1s timer, 500ms window watcher, tray events, hotkeys, MQTT bridge
│   │       ├── theme.rs                # shadcn/ui Zinc tokens, StatePalette profiles, Rainbow & dynamic contrast
│   │       ├── ui/
│   │       │   ├── mod.rs
│   │       │   └── icons.rs            # Dynamically tinted Lucide SVG vector icons
│   │       └── views/
│   │           ├── mod.rs
│   │           ├── bubble.rs           # Unified Focus Bubble (320x52 Idle, AwaitingDecision, Active & strict-break badge)
│   │           ├── horizon_bar.rs      # GPU Canvas semantic bar (3.0px static 4-color state progress)
│   │           ├── transitions.rs      # Universal incoming-state glow engine (30 fps on-demand 1600 ms StateChange, 3600 ms DoublePulse, EventPulse; exponential full-bleed bottom stops)
│   │           ├── configurator.rs     # Side-nav Settings window (640x500, 164px sidebar)
│   │           ├── friction.rs         # Friction Curtain (640x420, Levels 1, 2 & 3)
│   │           └── braindump.rs        # Floating quick-capture pill (480x64)
│   └── hyperlock-helper/               # Windows Service + privileged CLI for hosts management
│       ├── Cargo.toml
│       └── src/
│           ├── main.rs                 # CLI (apply/restore/status/--service/--install-service/--uninstall-service)
│           ├── pipe.rs                 # JSON Named Pipe protocol & strict domain validation
│           └── service.rs              # Windows SCM (HyperlockHelper) + Named Pipe SDDL under %ProgramData%\Hyperlock
├── crates/
│   ├── hyperlock-config/               # Embedded local SQLite (`hyperlock.db`, WAL) & config.toml persistence (`BubblePlacement`, `magnetic_snap`, `transition_animations_enabled`, `proportional_break_*`, `flow_nudge_*`, `StrictBreakBehavior`, `passive_reading_*`, `[integrations.webhook]`, `[integrations.mqtt]`, `LanguagePreference`, `EndOfFocusAction`, `StatePalette`, `strict_break_mode`)
│   ├── hyperlock-core/                 # State machine (`Focus`, `AwaitingDecision`, `FlowExtension`, `CircuitBreaker`, `ShortBreak`/`LongBreak`), proportional Flowtime breaks, extended Flow nudge, configurable strict break, local `UserPresence` evaluation, decoupled `events.rs`, blocker & braindump
│   └── hyperlock-platform/             # OS native adapters
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs                  # PlatformProvider trait, ServiceStatus, ChimeKind, OpenAppInfo, MonitorWorkArea
│           ├── chime.rs                # In-memory PCM/WAV synthesis (44.1 kHz 16-bit mono, OnceLock)
│           ├── dnd.rs                  # dnd-state.json persistence & crash recovery
│           ├── guard.rs                # ActiveLockGuard skipping empty domain sets, Drop, Mutex & ctrlc
│           ├── pipe_client.rs          # Named Pipe client \\.\pipe\hyperlock-helper & ShellExecuteExW
│           ├── presence.rs             # Pure privacy-preserving local presence classifier (RAM-only, no camera, no title/process logging)
│           ├── snap.rs                 # Pure multi-monitor 6-point magnetic snap solver & startup recovery
│           ├── windows.rs              # Core Audio, PlaySoundW, silent WinRT Toast, GetLastInputInfo, WTS session lock/foreground exe name, EnumDisplayMonitors/GetDpiForMonitor, GetAsyncKeyState, EnumWindows radar, Windows service & Win32/DWM
│           ├── macos.rs                # ActivationPolicy::Accessory + alert volume 0 + afplay/osascript + CGEventSource/CGSession lock + NSScreen work areas + System Events radar
│           └── linux.rs                # X11/Wayland radar + XScreenSaver idle + freedesktop ScreenSaver lock + _NET_WORKAREA DPI scaling + zbus Inhibit/Notify + pw-play/paplay/aplay
```

---

## 3. Visual System & Window Specification (`Iced` + `wgpu`)

### Aesthetic: *shadcn/ui Zinc + Native Translucent Glass ("Show, Don't Tell")*
- **Borderless Windows Excluded from Taskbar/Dock:** All windows use `decorations: false`, `transparent: true` (`iced::daemon::Appearance { background_color: Color::TRANSPARENT }`), `skip_taskbar: true` (Windows/Linux), and `ActivationPolicy::Accessory` (macOS). Window and tray icons are generated automatically from `apps/hyperlock/assets/icon.svg` (and optional `assets/tray.svg`) in `apps/hyperlock/build.rs` using `resvg`/`usvg`/`tiny-skia`/`png`/`ico`/`icns` + `winresource` on Windows.
- **Native Glass Materials (`window-vibrancy` + DWM):**
  - **Windows 11:** `DwmSetWindowAttribute` (`DWMWA_WINDOW_CORNER_PREFERENCE = 33`, `DWMWCP_ROUND = 2`) across all 4 windows and theme-calibrated `apply_acrylic` (`Some((250, 250, 250, 175))` in Light and `Some((9, 9, 11, 185))` in Dark, with `apply_mica` fallback).
  - **macOS:** `window_vibrancy::apply_vibrancy(&window, NSVisualEffectMaterial::HudWindow, None, Some(8.0))`.
  - **Linux (X11/Wayland):** Translucent Zinc glass surface with a `1.0px` `Zinc-200`/`Zinc-800` border.
- **Typography & Icons (`apps/hyperlock/src/ui/icons.rs`):** Default system UI font throughout; `JetBrains Mono` reserved strictly for timer digits (`25m`, `25:00`, `+04:12`) and the Level 2 challenge. Vector **Lucide** icons (`viewBox="0 0 24 24"`, `stroke-width="1.6"`) dynamically tinted via `svg::Style`. No brown noise or `rodio`; completion chimes are synthesized in pure Rust in memory.

### Color Tokens & State Profiles (`apps/hyperlock/src/theme.rs`)
- **Light / Warm Glass:** `Light` (`Zinc-50` `rgba(250, 250, 250, 0.78)`), `Paper` (warm cream `rgba(249, 245, 235, 0.84)`, `#292524`).
- **Dark Glass:** `Nord` (arctic matte `rgba(46, 52, 64, 0.84)`), `Midnight` (deep cobalt `rgba(11, 17, 32, 0.82)`), `Dark` (`Zinc-950` `rgba(9, 9, 11, 0.76)`).
- **Configurable Profiles (`StatePalette` in `hyperlock-config`, aligned order `Focus → Short Break → Long Break → Hyperfocus`):**
  - All palettes render strictly static 4-color mappings with zero continuous per-second hue rotation so visual stillness during focus is preserved.
  - `Standard` *(default)*: Focus `#0D9488`, Short Break `#10B981`, Long Break `#34D399`, Flow/Hyperfocus `#7C3AED`, Paused/CircuitBreaker `#D97706`.
  - `Heatmap`: Ordered red→green progression into Hyperfocus: Focus `#EF4444` (Red), Short Break `#F97316` (Orange), Long Break `#EAB308` (Yellow), Hyperfocus/Flow `#22C55E` (Green), Paused `#F59E0B`.
  - `Monochrome`: 4-step monotonic neutral scale adapted to theme polarity (Light: `#18181B` → `#52525B` → `#71717A` → `#A1A1AA`; Dark: `#71717A` → `#A1A1AA` → `#D4D4D8` → `#FAFAFA`) with automatic contrast on toggles, buttons, and text.
  - `Custom`: Reads `CustomStateColors { focus, flow, break_color, paused }` via `parse_hex_rgb`, falling back to `Standard` colors on invalid/empty values. *(Legacy `TrafficLight` and `Rainbow` variants remain supported for backward-compatible `config.toml` parsing as static 4-color palettes).*

### Specification of the 4 Windows (`iced::daemon`)
1. **Focus Bubble (`views/bubble.rs` — Unified Pill `320 × 52 px`, `BUBBLE_CORNER_RADIUS: 8.0`, `resizable: false`, `skip_taskbar: true`):**
   - *Neutral Border Rule & Pure Glass at Rest:* The capsule border (`bubble_border_overlay_style`) stays strictly neutral Zinc (`L1` hairline, `L2` medium, `L3` thick) above the glow layer across every state and alert — never tinted with semantic focus, break, flow, or strict-break warning colors. The left semantic dot (`8px`) and `HorizonBar` always render crisp, flat, and immediately in the active state's semantic color without radial bloom or crossfade blending. When no transition is playing (`active_transition.is_none()`), the pill interior renders pure translucent Zinc glass (`alpha == 0.0`).
   - *Universal Incoming-Color Glow (`views/transitions.rs`, `GlowCanvas`):* Composes `stack![bg_layer, glow_layer, border_layer, body]` inside a non-blocking `mouse_area` (`window::drag`). When `transition_animations_enabled` is `true`, `GlowCanvas` renders full-bleed inside the border (`inset = border_width / 2.0`, `radius = BUBBLE_CORNER_RADIUS - inset`) with a 5-stop exponential vertical gradient from bottom (`1.00`) up through `0.18` (`0.55`), `0.42` (`0.18`), `0.70` (`0.03`), and `0.90` (`0.00`) so the light originates flush against the bottom edges and corners with zero dark gap or horizontal seam:
     - **Universal `StateKind` rule:** Any `prev_kind != next_kind` (`Idle`, `Focus`, `Flow`, `AwaitingDecision`, `ShortBreak`, `LongBreak`, `CircuitBreaker`) where `next_kind != Idle` triggers **`StateChange`** (`1600 ms`, slow wave rising with `ease_in_out` in first `30%` to `WASH_PEAK_ALPHA = 0.13` and falling over `70%` via `ease_out_cubic` to exact `0.0`) using **exclusively the incoming state's semantic color** (zero color crossfading; entries to `FlowExtension` remain **100% silent** — zero chime or OS notification).
     - **Return to `Idle`:** Clears `active_transition = None` immediately so the capsule returns cleanly to pure neutral Zinc glass with zero residual outgoing glow.
     - **Same-state events:** `ExtendedFlowNudge` triggers **`DoublePulse`** (`3600 ms`, two slow `1800 ms` waves in Flow color); `StrictBreakReminder` / `StrictBreakReset` trigger a single **`EventPulse`** (`1600 ms` / `1200 ms`) in `STRICT_WARNING_AMBER`.
   - *Hybrid Positioning & Magnetic Snap:* All non-interactive pill regions initiate native window dragging (`window::drag`) without interfering with buttons, lock selector, or time scroll wheel. Supports **6 natural anchor points** (`TopLeft`, `TopCenter`, `TopRight`, `BottomLeft`, `BottomCenter`, `BottomRight`) plus arbitrary persisted coordinates (`BubblePlacement::Free { x, y }`) across multi-monitor `MonitorWorkArea` bounds in logical coordinates (taskbar/dock-safe). On drag release (verified via mouse-button polling or 120 ms debounce), `resolve_bubble_placement` snaps with cubic ease-out (`~135 ms`, 9 steps) to the nearest anchor within `snap_threshold_px` (`48 px`) when `magnetic_snap` is enabled, or soft-clamps to the active monitor otherwise and saves once to `config.toml`; startup uses `resolve_startup_position` to recover disconnected secondary monitors onto the primary work area. Auto-hides on blur if `is_pinned == false` or remains `AlwaysOnTop` when pinned.
   - *`Idle` View (`320 × 52 px`, padding `0 12px`):* No title input or circular dial.
     - *Left:* Compact 3-segment Lucide icon selector (`ShieldAlert`, `Lock`, `ShieldCheck`) with short hover tooltip and neutral border density change around the Bubble.
     - *Center:* Tabular `JetBrains Mono` readout (`17px`: `25:00`, `25m`, or `∞ Flow`); click toggles `MM:SS` vs `MM` and mouse wheel cycles quick presets (`5m`, `15m`, `25m`, `45m`, `Flow`).
     - *Right:* Circular `30 × 30 px` button with GPU-drawn `Play` triangle (`contrast_fg(focus_accent)`) plus `26 × 26 px` ghost `Pin` and `Settings` icon buttons (`Settings` tinted with focus accent when an update is ready).
   - *`AwaitingDecision` View (`320 × 52 px`, neutral `L1/L2/L3` border, controls always visible without hover):*
     - Keeps locks active while awaiting decision (`AskInPill`), displaying semantic dot + neutral `shadcn/ui` primary `Break Xm` button (`#FAFAFA`/`#18181B` in Dark Glass, `#18181B`/`#FAFAFA` in Light Glass; live `preview_next_break_secs()` duration scaling dynamically with `Focus + Flow` when proportional Flowtime breaks are enabled; `FinishToBreak` → releases locks and starts short or long break), ghost `+ Flow` button (`ContinueFlow` → `FlowExtension`), and subtle `×` (`Stop` → `Idle`). If `3 min` (`180 s`) elapse without user response while recent input is detected (`< 15 s`), automatically transitions to **Hyperfocus (`FlowExtension`)** silently via `StateChange`.
   - *Active View (`320 × 52 px` — `Focus`, `FlowExtension`, `CircuitBreaker`, `ShortBreak`, `LongBreak`):*
     - *At rest:* Solid semantic dot (`8px`) + state icon (`Coffee` with distinct short/long break colors, or lock icon during focus/Flow) on the left; `18px` `JetBrains Mono` clock on the right; `HorizonBar` (`3px`) along the bottom inner edge. When `StrictBreakReset` fires in `ResetTimer` mode, displays a `3 s` `"Break reset"` badge + `1200 ms` `EventPulse` bottom wash in `STRICT_WARNING_AMBER`; when `StrictBreakReminder` fires in `GentleReminder` mode, displays a `4 s` `"On break"` text alongside the uninterrupted countdown + `1600 ms` `EventPulse` bottom wash (plus silent OS notification if enabled). On `ExtendedFlowNudge` (default every `35 m` in `FlowExtension`), runs the `3600 ms` `DoublePulse` bottom wash and shows an inline clickable `"+35m · Break?"` pill for `10 s` leading straight to break. Local presence polling (`is_session_locked` + foreground executable base name in RAM only, never written to logs or SQLite and with zero camera/keystroke hooks) runs off the UI thread every `5 s` during the final minute of `Focus` and during `FlowExtension` to preserve `AutoFlow` during passive reading while pausing to `AwaitingDecision` (`FlowPausedByAway`) when `Away`.
     - *Hover reveal (`mouse_area`):* No clock pause/resume button anywhere (`+5m` handles brief interruptions and `×` aborts the block). In `Focus`: `+5m`, `Stop` (`×`), `Pin`, `Settings`. In `FlowExtension` / `CircuitBreaker`: primary `Coffee` + `"Break"` button (`FinishToBreak` chained to short/long break) plus `Stop` (`×`), `Pin`, `Settings`. In `ShortBreak` / `LongBreak`: `Skip` (`SkipForward` → `Idle`, guaranteed emergency exit even after resets), `Pin`, `Settings`.
2. **Settings Window (`views/configurator.rs` — `640 × 500 px`, `48px` header, `164px` sidebar, `4px` scrollbar, `44px` footer, `resizable: false`, `skip_taskbar: true`):**
   - *Strict Role:* Zero live timer controls. Bottom of sidebar shows a live update callout whenever a release or download is ready (`Update` / `Install now`) plus a `"New"` pill on **About**. Footer: `"Reset"` button on left and `"Auto-saved"` / banner status on right.
   - *5 Side Panels:*
     - **Focus:** Proportional interactive timeline (`Canvas`: `Focus`, `Short break` stepping `1, 5, 10, 15...`, `Long break`, `Max Flow`) with quick **Pomodoro (25/5/15)** reset (`apply_pomodoro_preset`) + behavior card using progressive disclosure: **"On focus end"** segmented control (`Ask` | `Break` | `Flow` via `EndOfFocusAction`), conditional **"Passive reading in Auto-Flow"** toggle (`passive_reading_auto_flow`, visible when `Flow` is selected), **"Proportional break (Flowtime)"** toggle with `1:5` | `1:4` | `1:3` ratio selector and live duration preview (`max_proportional_break_minutes` cap `30 m`), **"Soft nudge in extended Flow"** toggle with `30m` | `35m` | `45m` selector, **"Strict break"** toggle with `Reset timer` | `Gentle reminder` (`StrictBreakBehavior`) selector, `Completion sound` toggle with live speaker preview (`Volume2`), `Completion notification` toggle, and `Show seconds` toggle.
     - **Blocking:** Top **Web Blocker Service (UAC-free)** status card (`Active` / `Stopped` / `Not installed`) with single-UAC install/uninstall (`ShellExecuteExW`); `Blocked (L1/L2)` | `Allowed (L3)` mode selector; **Open apps now** card (background `list_open_windows()` refresh + one-click `+ Block`/`+ Allow`); **Quick packs** (*Social media*, *Video & streaming*, *News*, *Games*); **Import / Export** `.txt`/`.csv` via native `rfd` dialog; manual add bar (`Web | App`) and removable rule badges.
     - **Appearance:** Live **Language** segmented switcher (`System` | `Español` | `English`) with immediate cross-window + tray menu refresh, 6 theme swatches (`System`, `Light`, `Paper` / `Nord`, `Midnight`, `Dark`), full-width vertical **State colors** card (`Standard`, `Heatmap`, `Monochrome`, `Custom` + 4 hex rows with 6 Tailwind swatches), 2×3 `AnchorPreviewCanvas` 6-point magnetic screen anchor grid (`TopLeft`, `TopCenter`, `TopRight`, `BottomLeft`, `BottomCenter`, `BottomRight`, plus a discrete `"Free position"` badge when dragged off-anchor, smoothly animating clicks onto the bubble's active monitor), **"Magnetic edge snap"** toggle (`magnetic_snap`), **"Keep always on top at startup"** toggle (`always_on_top_by_default`), **"Transition animations"** toggle (`transition_animations_enabled`), and global Brain Dump hotkey capture/editor.
     - **Integrations:** Independent opt-in cards for **Outgoing Webhooks (HTTP POST)** (URL validation, masked Bearer token, event checkboxes, 3s timeout, inline test button) and **MQTT (Home Assistant / IoT)** (live status pill, broker host sanitization, port, TLS switch, masked credentials, `base_topic`/`discovery_prefix`/`device_id`, HA Auto-Discovery sensors & action buttons, connection test button).
     - **About:** Pre-scaled logo (`OUT_DIR/about_icon_80.rgba` via `FilterQuality::Bicubic`, rendered `40 × 40`), current version (`CARGO_PKG_VERSION`), license/target, **Feedback & diagnostics** card (*Report issue / Feedback* pre-filled GitHub Issue + *Copy diagnostics*), OS explorer shortcuts (`config.toml`, `hyperlock.db`, `~/Hyperlock/brain-dump.md`, `hyperlock.log`), and automatic GitHub Releases updater (checking on startup + every 4 h via `/releases/latest`, `/releases?per_page=5`, and web `expanded_assets` fallback using `ureq`, desktop notifications, and **Download & install** launching the OS installer cleanly).
3. **Friction Curtain (`views/friction.rs` — `640 × 420 px`, `Level::AlwaysOnTop`, `skip_taskbar: true`, centered):**
   - Shown on blocked app/site interception across active lock states, or when pressing `Stop` during the base `Focus` block (once in `AwaitingDecision`, `FlowExtension`, or `CircuitBreaker`, `Stop` releases blocks immediately without friction); enforces `L1` (10s + reason), `L2` (40 chars avoiding `0/O/1/I/l`, paste blocked, live mismatch feedback), or `L3` (180s).
4. **Brain Dump Pill (`views/braindump.rs` — `480 × 64 px`, `Level::AlwaysOnTop`, `skip_taskbar: true`, centered):**
   - Appends to `~/Hyperlock/brain-dump.md` on `Enter` and closes immediately.

---

## 4. System Tray Integration & Event Loop (`iced::daemon`)

1. **System Tray / Notification Area (`tray-icon`):**
   - Launches into the System Tray / Notification Area using `OUT_DIR/tray_icon_64.rgba` (`64×64` HiDPI, explicit `.with_id("hyperlock.tray.v2")`, plus `set_icon()` shell refresh) and opens the **Focus Bubble** anchored near the notification area.
   - Left-clicking the tray icon toggles the **Focus Bubble** visibility without opening the menu (menu appears on right-click) and without disturbing running timers or locks.
   - Localized tray context menu (refreshed live via `TrayMenuHandles`):
     - `toggle_bubble`: *"Show / Hide Focus Bubble"* / *"Mostrar / Minimizar Focus Bubble"*
     - `open_configurator`: *"Configure Hyperlock..."* / *"Configurar Hyperlock..."*
     - `brain_dump`: *"Quick Capture (Brain Dump)"* / *"Captura Rápida (Brain Dump)"*
     - `quit`: *"Quit and Restore Blocks"* / *"Salir y Restaurar Bloqueos"* (synchronously restores `hosts` and system mute state before exiting).
2. **Watchers & Subscriptions (`subscriptions.rs`):**
   - *Timer Tick (`1000 ms`):* Advances `TimerEngine` (`TimerCommand::Tick { idle_duration_ms }`), enforces `strict_break_mode` after `strict_break_grace_secs` (15 s + 5 s cooldown) emitting `StrictBreakReset`, chains 4-block cycles (`ShortBreak` on 1–3, `LongBreak` on 4), and dispatches `ChimeKind` / OS notifications asynchronously on `FocusCompleted` (skipped on Flow transitions), `CircuitBreakerReached`, and `BreakCompleted`.
   - *Transition Animation Tick (`33 ms` / 30 fps):* Dynamically subscribed **only** while any finite `ActiveTransition` (`active_transition.is_some()`) is in flight, returning immediately to `0.0` glow and zero extra redraws at rest or when `transition_animations_enabled` is `false`.
   - *Window Guard (`500 ms`):* Active during `Focus`, `AwaitingDecision`, `FlowExtension`, and `CircuitBreaker`. Queries `PlatformProvider::get_active_window()`, evaluates with `BlockerEngine`, and upon violation minimizes the offending window and raises the *Friction Curtain*.
   - *Global Hotkey (`global-hotkey`):* Listens for the configured shortcut (`Control+Shift+Space` by default) to open/focus `braindump.rs`.

---

## 5. OS Platform Adapters (`crates/hyperlock-platform`)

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
- **Windows (`windows.rs` + `chime.rs` + `dnd.rs` + `pipe_client.rs` + `hyperlock-helper`):** `active-win-pos-rs` + Win32 `GetForegroundWindow` / `ShowWindow(hwnd, SW_MINIMIZE)` + `GetLastInputInfo` (`GetTickCount().wrapping_sub(dwTime)`) for unprivileged global idle detection + `SystemParametersInfoW(SPI_GETWORKAREA)` + `DwmSetWindowAttribute` (`DWMWCP_ROUND`) / `apply_acrylic` + `skip_taskbar: true`.
  - **Built-in Chimes (`chime.rs` + `PlaySoundW`):** `chime.rs` synthesizes two `44.1 kHz` 16-bit mono PCM WAV buffers in pure Rust cached via `OnceLock<Vec<u8>>` (`FocusComplete` ~650 ms warm two-note chime; `BreakComplete` ~380 ms gentle bell). Played from memory via `PlaySoundW(..., SND_MEMORY | SND_ASYNC | SND_NODEFAULT)` without `SND_SYSTEM`, sounding on `hyperlock.exe`'s own session even while Core Audio mutes system sounds. Visual notifications use silent WinRT `ToastNotificationManager` (`<audio silent="true"/>`).
  - **UAC-Free Web Blocking (`HyperlockHelper` Service + Named Pipe `\\.\pipe\hyperlock-helper`):** `hyperlock-helper.exe --install-service` copies the binary to `C:\ProgramData\Hyperlock\hyperlock-helper.exe` and registers a `SERVICE_AUTO_START` service (`--service`). The pipe server creates the endpoint with SDDL `D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;IU)` allowing unprivileged clients to send line-delimited JSON (`ping`, `apply`, `restore`), validates domains strictly (`[a-z0-9.-]`, no spaces/`#`/newlines, max 253), and restores `hosts` + runs `ipconfig /flushdns` on `SERVICE_CONTROL_STOP` / `SERVICE_CONTROL_SHUTDOWN`. Clients skip helper calls when there are no effective domains, connect with a `1500 ms` timeout, and fall back to `ShellExecuteExW("runas")` only when the service is not installed.
  - **Core Audio System-Sound Mute (`IAudioSessionManager2` + `ISimpleAudioVolume`):** Initializes COM (`CoInitializeEx(..., COINIT_MULTITHREADED)` tolerating `RPC_E_CHANGED_MODE`), opens `IMMDeviceEnumerator::GetDefaultAudioEndpoint(eRender, eMultimedia)`, enumerates sessions via `GetSessionEnumerator`, identifies the system sounds session via `IAudioSessionControl2::IsSystemSoundsSession() == S_OK`, snapshots `GetMute()` in memory and `%LocalAppData%\hyperlock\dnd-state.json`, and calls `SetMute(true)` without affecting music or calls. On deactivation or startup `recover_pending_dnd()`, restores `SetMute(prev_muted)` and deletes `dnd-state.json`.
  - **Open-App Radar (`list_open_windows`):** `EnumWindows` filtering `IsWindowVisible` and non-empty titles, excluding `WS_EX_TOOLWINDOW` and the current process, resolving executable names via `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` + `QueryFullProcessImageNameW`, and deduplicating per app.
- **macOS (`macos.rs`):** `NSApplicationActivationPolicy::Accessory` (hidden from Dock) + `active-win-pos-rs` + `CGEventSourceSecondsSinceLastEventType` + `NSScreen.visibleFrame` + AppleScript (`System Events` front window hiding & regular app radar) + `afplay` over cached WAV + silent notification via `osascript` + alert volume save/restore (`set volume alert volume 0`).
- **Linux (`linux.rs`):** `active-win-pos-rs` on X11 with Wayland D-Bus fallbacks (KWin / GNOME Shell), `x11rb` (`_NET_WM_STATE_SKIP_TASKBAR` / `_NET_WORKAREA` / `_NET_CLIENT_LIST` radar / `screensaver::query_info` idle with `None` fallback), `pw-play`/`paplay`/`aplay` with silent fallback, and `zbus` over `org.freedesktop.Notifications` (`Inhibit` / `UnInhibit` + `Notify` with `suppress-sound: true`).
- **`ActiveLockGuard` & `hosts` Recovery:** Skips helper calls when no domains are active, serializes `activate`/`deactivate`, offloads I/O off the UI thread (`tokio::task::spawn_blocking`), uses atomic writes with `fsync` + transient-lock retries, and cleans up orphaned temp files. Beyond `Drop`, `Quit`, `ctrlc`, and `HyperlockHelper` start/stop hooks, [`recover_orphaned_hosts_if_present`](crates/hyperlock-platform/src/guard.rs) scans on startup for stale `# >>> HYPERLOCK-START` blocks left by sudden power loss and cleans them automatically.

---

## 6. Cross-Platform Distribution & CI/CD (`.github/workflows/release.yml`)

Triggered automatically on `v*` tags (e.g., `v0.3.0`) or manually via `workflow_dispatch`, built with `RUSTFLAGS="-D warnings"` and `Swatinem/rust-cache@v2`:

1. **Deterministic Asset Export (`apps/hyperlock/build.rs`):**
   - `winresource` remains isolated under `[target.'cfg(windows)'.build-dependencies]` and guarded with `#[cfg(target_os = "windows")]` so Linux and macOS builds compile cleanly.
   - When `HYPERLOCK_EXPORT_ASSETS_DIR` is set, `build.rs` exports `hyperlock.ico`, `icon_256.png`, `icon_512.png`, and `hyperlock.icns` into that directory for packaging steps.
2. **Platform Jobs:**
   - **`windows` (`windows-latest`):** Runs `cargo fmt --all --check`, `cargo test --workspace`, and `cargo build --release --workspace`; builds the Inno Setup installer (`Hyperlock-${VERSION}-windows-x64-setup.exe` via `packaging/windows/hyperlock.iss`, used by the built-in auto-updater) and archives `hyperlock.exe`, `hyperlock-helper.exe`, `hyperlock.ico`, `LICENSE`, and `README.md` into `hyperlock-${TAG}-windows-x86_64.zip`.
   - **`linux` (`ubuntu-latest`):** Installs GTK3 / AppIndicator / X11 / Wayland / XScreenSaver / xdo / ALSA headers, verifies tests + `--release` build, and produces `hyperlock-${TAG}-linux-x86_64.tar.gz` (with `install.sh`, `hyperlock.desktop`, and `512px` icon) plus `hyperlock_${VERSION}_amd64.deb` (`dpkg-deb --build`).
   - **`macos` (`macos-latest`):** Compiles both `aarch64-apple-darwin` and `x86_64-apple-darwin`, constructs `Hyperlock.app` bundles (`CFBundleIdentifier: work.lexcard.hyperlock`, `LSUIElement: true`, ad-hoc `codesign --force --deep --sign -`), and packages `hyperlock-${TAG}-macos-aarch64.dmg` and `hyperlock-${TAG}-macos-x86_64.dmg` via `hdiutil create`.
   - **`publish`:** Downloads all artifacts, generates `SHA256SUMS.txt`, and publishes the GitHub Release via `softprops/action-gh-release@v2` including OS-specific installation instructions.
3. **Sync with `updater.rs`:** `select_asset_for_target` automatically selects the matching OS/arch artifact based on `std::env::consts::OS` and `std::env::consts::ARCH` (`aarch64` vs `x86_64` `.dmg`, Linux `.deb`/`.tar.gz`, Windows installer `.exe`/`.zip`).
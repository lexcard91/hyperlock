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
│   │           ├── braindump.rs        # Floating quick-capture pill (480x64)
│   │           └── onboarding.rs       # 4-step Guided Tour & optional blocking window (580x520)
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

### Aesthetic: *shadcn/ui Zinc Solid Opaque Surfaces ("Show, Don't Tell")*
- **Borderless Windows Excluded from Taskbar/Dock:** All windows use `decorations: false`, `skip_taskbar: true` (Windows/Linux), and `ActivationPolicy::Accessory` (macOS); only the floating pill sets `transparent: true` (with `iced::daemon::Appearance { background_color: Color::TRANSPARENT }`) to clip rounded corners, while secondary windows set `transparent: false`. Window and tray icons are generated automatically from `apps/hyperlock/assets/icon.svg` (and optional `assets/tray.svg`) in `apps/hyperlock/build.rs` using `resvg`/`usvg`/`tiny-skia`/`png`/`ico`/`icns` + `winresource` on Windows, and both `apps/hyperlock/build.rs` and `apps/hyperlock-helper/build.rs` embed coherent `VS_VERSION_INFO` PE metadata (`ProductName`, `FileDescription`, `CompanyName`, `OriginalFilename`, `InternalName`, `LegalCopyright`, `CARGO_PKG_VERSION`).
- **Solid Opaque Surfaces Across All OSes (`alpha = 1.0`):**
  - **Floating Pill (`views/bubble.rs`):** Window keeps `transparent: true` and `Color::TRANSPARENT` viewport exclusively so the `8.0 px` rounded pill corners clip cleanly without dark rectangular artifacts (paired on Windows 11 with `DwmSetWindowAttribute` `DWMWA_WINDOW_CORNER_PREFERENCE = 33`, `DWMWCP_ROUND = 2`). Inside the clipped capsule, `bg_layer` fills 100% opaque `canvas_bg` (`a = 1.0`) with zero OS vibrancy/Acrylic translucency.
  - **Secondary Windows (Configurator, Friction, Brain Dump):** Configured with `transparent: false` and `0.0` shell outer corner radius (`solid_shell_style(palette, 0.0)`), rendering 100% solid theme canvas surfaces on Linux, Windows 11, and macOS without desktop bleed-through.
- **Typography & Icons (`apps/hyperlock/src/ui/icons.rs`):** Default system UI font throughout; `JetBrains Mono` reserved strictly for timer digits (`25m`, `25:00`, `+04:12`) and the Level 2 challenge. Vector **Lucide** icons (`viewBox="0 0 24 24"`, `stroke-width="1.6"`) dynamically tinted via `svg::Style`. No brown noise or `rodio`; completion chimes are synthesized in pure Rust in memory.

### Color Tokens & State Profiles (`apps/hyperlock/src/theme.rs`)
- **Light Themes (`a = 1.0`):** `Light` (`Zinc-50` `#FAFAFA`), `Paper` (warm cream `#F9F5EB`, `#292524`).
- **Dark Themes (`a = 1.0`):** `Nord` (arctic matte `#2E3440`), `Midnight` (deep cobalt `#0B1120`), `Dark` (`Zinc-950` `#09090B`).
- **Configurable Profiles (`StatePalette` in `hyperlock-config`, aligned order `Focus → Short Break → Long Break → Hyperfocus`):**
  - All palettes render strictly static 4-color mappings with zero continuous per-second hue rotation so visual stillness during focus is preserved.
  - `Standard` *(default)*: Focus `#0D9488`, Short Break `#10B981`, Long Break `#34D399`, Flow/Hyperfocus `#7C3AED`, Paused/CircuitBreaker `#D97706`.
  - `Heatmap`: Ordered red→green progression into Hyperfocus: Focus `#EF4444` (Red), Short Break `#F97316` (Orange), Long Break `#EAB308` (Yellow), Hyperfocus/Flow `#22C55E` (Green), Paused `#F59E0B`.
  - `Monochrome`: 4-step monotonic neutral scale adapted to theme polarity (Light: `#18181B` → `#52525B` → `#71717A` → `#A1A1AA`; Dark: `#71717A` → `#A1A1AA` → `#D4D4D8` → `#FAFAFA`) with automatic contrast on toggles, buttons, and text.
  - `Custom`: Reads `CustomStateColors { focus, flow, break_color, paused }` via `parse_hex_rgb`, falling back to `Standard` colors on invalid/empty values. *(Legacy `TrafficLight` and `Rainbow` variants remain supported for backward-compatible `config.toml` parsing as static 4-color palettes).*

### Specification of the 4 Windows (`iced::daemon`)
1. **Focus Bubble (`views/bubble.rs` — Unified Pill `320 × 52 px`, `BUBBLE_CORNER_RADIUS: 8.0`, `resizable: false`, `skip_taskbar: true`):**
   - *Neutral Border Rule & Solid Zinc Surface at Rest:* The capsule border (`bubble_border_overlay_style`) stays strictly neutral Zinc (`L1` hairline, `L2` medium, `L3` thick) above the glow layer across every state and alert — never tinted with semantic focus, break, flow, or strict-break warning colors. The left semantic dot (`8px`) and `HorizonBar` always render crisp, flat, and immediately in the active state's semantic color without radial bloom or crossfade blending. When no transition is playing (`active_transition.is_none()`), the pill interior renders 100% opaque solid Zinc (`canvas_bg`, `alpha == 1.0`, `GlowCanvas` wash `alpha == 0.0`).
   - *Universal Incoming-Color Glow (`views/transitions.rs`, `GlowCanvas`):* Composes `stack![bg_layer, glow_layer, border_layer, body]` inside a non-blocking `mouse_area` (`window::drag`). When `transition_animations_enabled` is `true`, `GlowCanvas` renders full-bleed inside the border (`inset = border_width / 2.0`, `radius = BUBBLE_CORNER_RADIUS - inset`) with a 5-stop exponential vertical gradient from bottom (`1.00`) up through `0.18` (`0.55`), `0.42` (`0.18`), `0.70` (`0.03`), and `0.90` (`0.00`) so the light originates flush against the bottom edges and corners with zero dark gap or horizontal seam:
     - **Universal `StateKind` rule:** Any `prev_kind != next_kind` (`Idle`, `Focus`, `Flow`, `AwaitingDecision`, `ShortBreak`, `LongBreak`, `CircuitBreaker`) where `next_kind != Idle` triggers **`StateChange`** (`1600 ms`, slow wave rising with `ease_in_out` in first `30%` to `WASH_PEAK_ALPHA = 0.13` and falling over `70%` via `ease_out_cubic` to exact `0.0`) using **exclusively the incoming state's semantic color** (zero color crossfading; entries to `FlowExtension` remain **100% silent** — zero chime or OS notification).
     - **Return to `Idle`:** Clears `active_transition = None` immediately so the capsule returns cleanly to solid neutral Zinc with zero residual outgoing glow.
     - **Same-state events:** `ExtendedFlowNudge` triggers **`DoublePulse`** (`3600 ms`, two slow `1800 ms` waves in Flow color); `StrictBreakReminder` / `StrictBreakReset` trigger a single **`EventPulse`** (`1600 ms` / `1200 ms`) in `STRICT_WARNING_AMBER`.
   - *Hybrid Positioning & Magnetic Snap:* All non-interactive pill regions initiate native window dragging (`window::drag`) without interfering with buttons, lock selector, or time scroll wheel. Supports **6 natural anchor points** (`TopLeft`, `TopCenter`, `TopRight`, `BottomLeft`, `BottomCenter`, `BottomRight`) plus arbitrary persisted coordinates (`BubblePlacement::Free { x, y }`) across multi-monitor `MonitorWorkArea` bounds in logical coordinates (taskbar/dock-safe). On drag release (verified via mouse-button polling or 120 ms debounce), `resolve_bubble_placement` snaps with cubic ease-out (`~135 ms`, 9 steps) to the nearest anchor within `snap_threshold_px` (`48 px`) when `magnetic_snap` is enabled, or soft-clamps to the active monitor otherwise and saves once to `config.toml`; startup uses `resolve_startup_position` to recover disconnected secondary monitors onto the primary work area. Auto-hides on blur if `is_pinned == false` or remains `AlwaysOnTop` when pinned.
   - *Symmetrical Fixed Grid (`320 × 52 px`, padding `[0, 10]` -> `300 px` inner width, full `52 px` vertical centering):* Unifies all pill states onto three fixed columns overlaid with bottom `HorizonBar` inside a `Stack` so toggling states or hovering never shifts horizontal or vertical coordinates:
     1. **Status Zone (`110 px`, left-aligned):** `Idle` shows the 3-segment lock level selector (`ShieldAlert`, `Lock`, `ShieldCheck`); active states show an `8 px` semantic dot + `14 px` state/lock icon (or compact label `"Break"` / `"Descanso"` on `AwaitingDecision`, `"Break?"` / `"¿Descanso?"` on `ExtendedFlowNudge`, `"On break"` / `"En descanso"` / reset notice in amber on strict break alerts).
     2. **Time Zone (`80 px`, centered on `x = 160 px`):** `16 px` tabular `JetBrains Mono` readout centered horizontally and vertically (`Horizontal::Center`, `Vertical::Center`) within the `80 px` middle column (`x = 120..200 px`, exact axis `x = 160 px`) across all states and formats (`25:00`, `+180:00`, `25m`, `10m`). In `Idle`, renders inside `IdleClockCanvas` (click toggles `MM:SS` vs `MM`; scroll cycles `5m`, `15m`, `25m`, `45m`, `Flow`). In `AwaitingDecision`, renders `MM:SS` of `preview_next_break_secs()` tinted with the next break semantic color (`ShortBreak` / `LongBreak`).
     3. **Right Utility & Action Zone (`110 px` exact sub-slots: `6 | 32 | 4 | 16 | 4 | 48`):** Fixed-width `Space` placeholders reserve unrendered slots so icons never jump on hover:
        - *`Advance` (`32 px`, centered):* `30 × 30 px` `Play` circle (`focus_accent`) in `Idle`; neutral bordered `+5m` pill in `Focus` on hover; subtle neutral `Coffee` circle in `FlowExtension`/`CircuitBreaker` on hover; high-contrast `shadcn/ui` primary `Coffee` circle (`neutral_primary_button_style`) without hover in `AwaitingDecision` and `ExtendedFlowNudge`.
        - *`Stop` (`16 px`, centered):* Rounded filled `StopSquare` (`9 px`, `IconKind::StopSquare`) in `Focus`/`FlowExtension`/`CircuitBreaker` on hover and without hover in `AwaitingDecision`/`ExtendedFlowNudge`; `SkipForward` (`13.5 px`) in breaks on hover. No Pause button anywhere.
        - *`Pin · Settings` (`48 px`, right-aligned `22 | 4 | 22`):* Visible in `Idle` at rest and in all active states on hover (including `ExtendedFlowNudge` on hover); replaced by bordered neutral `+ Flow` pill (`48 × 24 px`) in `AwaitingDecision`. Active `Pin` uses strictly monochrome neutral styling (`rgba(255,255,255,0.12)` + `#FAFAFA` on Dark theme; `rgba(24,24,27,0.10)` + `#18181B` on Light theme atop the 100% opaque surface — never colored with `focus_accent`). `HorizonBar` (`3 px`) overlays along the bottom inner edge inside the `Stack` (`100%` fill in `AwaitingDecision` using `next_break` color; omitted in `Idle`) so the main `Row` stays vertically centered in `52 px`. Local presence polling (`is_session_locked` + foreground executable base name in RAM only, never persisted) preserves `AutoFlow` during passive reading and pauses to `AwaitingDecision` when `Away`.
2. **Settings Window (`views/configurator.rs` — `640 × 500 px`, `48px` header, `164px` sidebar, `4px` scrollbar, `44px` footer, `resizable: false`, `skip_taskbar: true`):**
   - *Strict Role:* Zero live timer controls. Bottom of sidebar shows a live update callout whenever a release or download is ready (`Update` / `Install now`) plus a `"New"` pill on **About**. Footer: `"Reset"` button on left and `"Auto-saved"` / banner status on right.
   - *5 Side Panels:*
     - **Focus:** Proportional interactive timeline (`Canvas`: `Focus`, `Short break` stepping `1, 5, 10, 15...`, `Long break`, `Max Flow`) with quick **Pomodoro (25/5/15)** reset (`apply_pomodoro_preset`) + behavior card using progressive disclosure: **"On focus end"** segmented control (`Ask` | `Break` | `Flow` via `EndOfFocusAction`), conditional **"Passive reading in Auto-Flow"** toggle (`passive_reading_auto_flow`, visible when `Flow` is selected), **"Proportional break (Flowtime)"** toggle with `1:5` | `1:4` | `1:3` ratio selector and live duration preview (`max_proportional_break_minutes` cap `30 m`), **"Soft nudge in extended Flow"** toggle with `30m` | `35m` | `45m` selector, **"Strict break"** toggle with `Reset timer` | `Gentle reminder` (`StrictBreakBehavior`) selector, `Completion sound` toggle with live speaker preview (`Volume2`), `Completion notification` toggle, and `Show seconds` toggle.
     - **Blocking:** Top **Web Blocker Service (UAC-free)** status card (`Active` / `Stopped` / `Not installed`) with single-UAC install/uninstall (`ShellExecuteExW`); `Blocked (L1/L2)` | `Allowed (L3)` mode selector; **Open apps now** card (background `list_open_windows()` refresh + one-click `+ Block`/`+ Allow`); **Quick packs** (*Social media*, *Video & streaming*, *News*, *Games*); **Import / Export** `.txt`/`.csv` via native `rfd` dialog; manual add bar (`Web | App`) and removable rule badges.
     - **Appearance:** Live **Language** segmented switcher (`System` | `Español` | `English`) with immediate cross-window + tray menu refresh, 6 theme swatches (`System`, `Light`, `Paper` / `Nord`, `Midnight`, `Dark`), full-width vertical **State colors** card (`Standard`, `Heatmap`, `Monochrome`, `Custom` + 4 hex rows with 6 Tailwind swatches), 2×3 `AnchorPreviewCanvas` 6-point magnetic screen anchor grid (`TopLeft`, `TopCenter`, `TopRight`, `BottomLeft`, `BottomCenter`, `BottomRight`, plus a discrete `"Free position"` badge when dragged off-anchor, smoothly animating clicks onto the bubble's active monitor), **"Magnetic edge snap"** toggle (`magnetic_snap`), **"Keep always on top at startup"** toggle (`always_on_top_by_default`), **"Transition animations"** toggle (`transition_animations_enabled`), and global Brain Dump hotkey capture/editor.
     - **Integrations:** Independent opt-in cards for **Outgoing Webhooks (HTTP POST)** (URL validation, masked Bearer token, event checkboxes, 3s timeout, inline test button) and **MQTT (Home Assistant / IoT)** (live status pill, broker host sanitization, port, TLS switch, masked credentials, `base_topic`/`discovery_prefix`/`device_id`, HA Auto-Discovery sensors & action buttons, connection test button).
     - **About:** Pre-scaled logo (`OUT_DIR/about_icon_80.rgba` via `FilterQuality::Bicubic`, rendered `40 × 40`), current version (`CARGO_PKG_VERSION`), license/target, **Guide & What's New** card (*What's New* offline-first release notes link `v<CARGO_PKG_VERSION>` + *Replay user guide*), **Feedback & diagnostics** card (*Report issue / Feedback* pre-filled GitHub Issue + *Copy diagnostics*), OS explorer shortcuts (`config.toml`, `hyperlock.db`, `~/Hyperlock/brain-dump.md`, `hyperlock.log`), and automatic GitHub Releases updater (checking on startup + every 4 h via `/releases/latest`, `/releases?per_page=5`, and web `expanded_assets` fallback using `ureq`, desktop notifications, and **Download & install** launching the OS installer cleanly). When `has_unseen_update` is true, a dismissible top banner (*"Updated to Hyperlock vX.Y.Z"*) and an `Idle`-only indicator dot on the bubble Settings icon clear `has_unseen_update` and persist `last_seen_version` once opened or dismissed.
3. **Friction Curtain (`views/friction.rs` — `640 × 420 px`, `Level::AlwaysOnTop`, `skip_taskbar: true`, centered):**
   - Shown on blocked app/site interception across active lock states, or when pressing `Stop` during the base `Focus` block (once in `AwaitingDecision`, `FlowExtension`, or `CircuitBreaker`, `Stop` releases blocks immediately without friction); enforces `L1` (10s + reason), `L2` (40 chars avoiding `0/O/1/I/l`, paste blocked, live mismatch feedback), or `L3` (180s).
4. **Brain Dump Pill (`views/braindump.rs` — `480 × 64 px`, `Level::AlwaysOnTop`, `skip_taskbar: true`, centered):**
   - Appends to `~/Hyperlock/brain-dump.md` on `Enter` and closes immediately.
5. **Onboarding & Guided Tour (`views/onboarding.rs` — `580 × 520 px`, `Level::Normal`, centered, 100% opaque):**
   - Supports `FirstRun` (shown automatically on clean installs when `config.toml` does not exist on disk yet, deferring the Focus Bubble until completed/skipped) and non-destructive `Replay` (opened from **Settings → About** without overwriting custom rules or manual targets).
   - 4 interactive steps: (1) 4-state cycle mini-simulator (`Pomodoro`, `Flow`, `Short Break`, `Long Break`), (2) `320 × 52 px` Focus Bubble anatomy replica with dynamic `brain_dump_hotkey` callout, (3) optional distraction blocking (`social`, `streaming`, `gaming`, `news` linked to `default-focus` via `preset_ids` + non-blocking `hosts` helper check/setup), and (4) 3-block Configurator map.

---

## 4. System Tray Integration & Event Loop (`iced::daemon`)

1. **System Tray / Notification Area (`tray-icon`):**
   - Launches into the System Tray / Notification Area using `OUT_DIR/tray_icon_64.rgba` (`64×64` HiDPI, explicit `.with_id("hyperlock.tray.v2")`, plus `set_icon()` shell refresh) and opens the **Focus Bubble** anchored near the notification area (or the Onboarding tour on clean install).
   - Left-clicking the tray icon toggles the **Focus Bubble** visibility without opening the menu (menu appears on right-click) and without disturbing running timers or locks.
   - Localized tray context menu (refreshed dynamically on discrete events via `TrayMenuHandles`):
     - `toggle_bubble`: *"Show / Hide Focus Bubble"* / *"Mostrar / Minimizar Focus Bubble"*
     - `open_configurator`: *"Configure Hyperlock..."* / *"Configurar Hyperlock..."*
     - `brain_dump`: *"Quick Capture (Brain Dump)"* / *"Captura Rápida (Brain Dump)"*
     - `whats_new`: *"What's New?"* / *"¿Qué hay de nuevo?"* (opens `https://github.com/lexcard91/hyperlock/releases/tag/v<CARGO_PKG_VERSION>` offline-first on click and persists `last_seen_version`)
     - Dynamic `Quota` pass items (`quota_start:<id>` / `quota_end:<id>`, rebuilt strictly on discrete state transitions — startup, rule edits, pass start/end/expiry, timer transitions, completed focus cycles, rollover, and language change — with zero 1 s tray polling).
     - `quit`: *"Quit and Restore Blocks"* / *"Salir y Restaurar Bloqueos"* (synchronously revokes active quota passes, restores transient `hosts`, preserves persistent rules, and restores system mute state before exiting).
2. **Watchers & Subscriptions (`subscriptions.rs`):**
   - *Timer Tick (`1000 ms`):* Advances `TimerEngine` (`TimerCommand::TickWithPresence`), enforces `strict_break_mode` after `strict_break_grace_secs` (15 s + 5 s cooldown) emitting `StrictBreakReset`, chains 4-block cycles (`ShortBreak` on 1–3, `LongBreak` on 4), and dispatches `ChimeKind` / OS notifications asynchronously on `FocusCompleted` (skipped on Flow transitions), `CircuitBreakerReached`, and `BreakCompleted`.
   - *Configurator Countdown Tick (`1000 ms`):* Conditionally subscribed **only** when the Configurator window is open AND either an `L2` ratchet friction modal (`60 s`) is active or `ConfigTab::Blocks` has a live active pass (`MM:SS`).
   - *Transition Animation Tick (`33 ms` / 30 fps):* Dynamically subscribed **only** while any finite `ActiveTransition` (`active_transition.is_some()`) is in flight, returning immediately to `0.0` glow and zero extra redraws at rest or when `transition_animations_enabled` is `false`.
   - *Window Guard (`500 ms`):* Active during `Focus`, `AwaitingDecision`, `FlowExtension`, `CircuitBreaker`, and conditionally in `Idle`/Break whenever persistent/quota apps are effectively blocked or active passes/Detox rules exist.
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
- **Windows (`windows.rs` + `chime.rs` + `dnd.rs` + `pipe_client.rs` + `hyperlock-helper`):** `active-win-pos-rs` + Win32 `GetForegroundWindow` / `ShowWindow(hwnd, SW_MINIMIZE)` + `GetLastInputInfo` (`GetTickCount().wrapping_sub(dwTime)`) for unprivileged global idle detection + `SystemParametersInfoW(SPI_GETWORKAREA)` + `DwmSetWindowAttribute` (`DWMWCP_ROUND`) on the floating pill + `skip_taskbar: true`.
  - **Built-in Chimes (`chime.rs` + `PlaySoundW`):** `chime.rs` synthesizes two `44.1 kHz` 16-bit mono PCM WAV buffers in pure Rust cached via `OnceLock<Vec<u8>>` (`FocusComplete` ~650 ms warm two-note chime; `BreakComplete` ~380 ms gentle bell). Played from memory via `PlaySoundW(..., SND_MEMORY | SND_ASYNC | SND_NODEFAULT)` without `SND_SYSTEM`, sounding on `hyperlock.exe`'s own session even while Core Audio mutes system sounds. Visual notifications use silent WinRT `ToastNotificationManager` (`<audio silent="true"/>`).
  - **UAC-Free Web Blocking (`HyperlockHelper` Service + Named Pipe `\\.\pipe\hyperlock-helper`):** `hyperlock-helper.exe --install-service` copies the binary to `C:\ProgramData\Hyperlock\hyperlock-helper.exe` and registers a `SERVICE_AUTO_START` service (`--service`). The pipe server creates the endpoint with SDDL `D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;IU)` allowing unprivileged clients to send line-delimited JSON (`ping`, `apply`, `restore`), validates domains strictly (`[a-z0-9.-]`, no spaces/`#`/newlines, max 253), and restores `hosts` + runs `ipconfig /flushdns` on `SERVICE_CONTROL_STOP` / `SERVICE_CONTROL_SHUTDOWN`. Clients skip helper calls when there are no effective domains, connect with a `1500 ms` timeout, and fall back to `ShellExecuteExW("runas")` only when the service is not installed.
  - **Core Audio System-Sound Mute (`IAudioSessionManager2` + `ISimpleAudioVolume`):** Initializes COM (`CoInitializeEx(..., COINIT_MULTITHREADED)` tolerating `RPC_E_CHANGED_MODE`), opens `IMMDeviceEnumerator::GetDefaultAudioEndpoint(eRender, eMultimedia)`, enumerates sessions via `GetSessionEnumerator`, identifies the system sounds session via `IAudioSessionControl2::IsSystemSoundsSession() == S_OK`, snapshots `GetMute()` in memory and `%LocalAppData%\hyperlock\dnd-state.json`, and calls `SetMute(true)` without affecting music or calls. On deactivation or startup `recover_pending_dnd()`, restores `SetMute(prev_muted)` and deletes `dnd-state.json`.
  - **Open-App Radar (`list_open_windows`):** `EnumWindows` filtering `IsWindowVisible` and non-empty titles, excluding `WS_EX_TOOLWINDOW` and the current process, resolving executable names via `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` + `QueryFullProcessImageNameW`, and deduplicating per app.
- **macOS (`macos.rs`):** `NSApplicationActivationPolicy::Accessory` (hidden from Dock) + `active-win-pos-rs` + `CGEventSourceSecondsSinceLastEventType` + `NSScreen.visibleFrame` + AppleScript (`System Events` front window hiding & regular app radar) + `afplay` over cached WAV + silent notification via `osascript` + alert volume save/restore (`set volume alert volume 0`).
- **Linux (`linux.rs`):** `active-win-pos-rs` on X11 with Wayland D-Bus fallbacks (KWin / GNOME Shell), `x11rb` (`_NET_WM_STATE_SKIP_TASKBAR` / `_NET_WORKAREA` / `_NET_CLIENT_LIST` radar / `screensaver::query_info` idle with `None` fallback), `pw-play`/`paplay`/`aplay` with silent fallback, and `zbus` over `org.freedesktop.Notifications` (`Inhibit` / `UnInhibit` + `Notify` with `suppress-sound: true`).
- **`ActiveLockGuard` & Declarative `hosts` Reconciliation:** Skips helper calls when `effective_set.domains` matches the cached `last_applied_domains` (seeded on startup via read-only `read_applied_hosts_domains_in` so matching persistent rules never trigger spurious elevation), serializes `reconcile_blocks`, offloads I/O off the UI thread (`tokio::task::spawn_blocking`), uses atomic writes with `fsync` + transient-lock retries, and preserves persistent rules (`Always`, active `Detox`, and `Quota`) across `Quit`, `ctrlc`, and `Drop` while cleanly removing `DuringFocus` and restoring DND. Startup reconciliation expires finished `Detox` rules and cleans orphaned `# >>> HYPERLOCK-START` blocks automatically whenever no persistent rules expect them.

---

## 6. Independent Blocking Rules Engine

Hyperlock models blocking as a set of **simultaneous, independent `BlockRule` entries** (`crates/hyperlock-config/src/rules.rs`, `crates/hyperlock-core/src/blocking.rs`) whose union forms the live `EffectiveBlockSet` (`domains` + `apps`) enforced by the OS layer.

1. **Four Independent Rule Modes (`RuleMode`):**
   - **`DuringFocus { include_breaks }`:** Active while Focus/Pomodoro locks are engaged (`Focus`, `FlowExtension`, `AwaitingDecision`, `CircuitBreaker`), and optionally also during `ShortBreak`/`LongBreak` when `include_breaks == true` (default `false`; still excluded from `compute_persistent_block_set` on shutdown, while `L2`/`L3` ratchet locks prevent weakening during active breaks it enforces). Automatically migrated from legacy blocklist fields / SQLite entries into the idempotent `"default-focus"` rule (`AppConfig::migrate_legacy_blocks`).
   - **`Always`:** Enforced 24/7 across `Idle`, breaks, focus, and even after closing Hyperlock (`compute_persistent_block_set`).
   - **`Detox { ends_at_utc }`:** Enforced 24/7 until exact Unix UTC timestamp `ends_at_utc`; auto-disabled deterministically via `expire_finished_detox_rules` once `now_utc >= ends_at_utc`.
   - **`Quota { source, pass_duration_minutes, allow_during_breaks }`:** Blocked by default (`DailyFixed` or `EarnedByFocus` budget) and temporarily suspended only while a valid `ActivePass` (`now_utc < expires_at_utc`) is active under the **Idle-only default policy**:
     - During `Focus` / `FlowExtension`, **Focus always takes absolute priority** (valid passes never unblock targets during focus).
     - During breaks, blocked unless `allow_during_breaks == true` (defaults to `false`).
     - In `Idle`, an unexpired `ActivePass` suspends that rule cleanly.

2. **`L1 / L2 / L3` Ratchet Guard Matrix (`evaluate_rule_mutation`):**
   - **Hardening mutations** (`AddTarget`, `Enable`, `RaiseLockLevel`, `ExtendDetox`, `TightenQuota`) are **always `Allowed`** across every level and state.
   - **Weakening mutations** (`RemoveTarget`, `Disable`, `Delete`, `LowerLockLevel`, `ShortenDetox`, `LoosenQuota`, `BypassQuotaWhenEmpty`) enforce strict per-level ratchets:
     | Mode | `Level1` | `Level2` | `Level3` |
     | :--- | :--- | :--- | :--- |
     | **`DuringFocus`** | `Allowed` | `Denied(DuringActiveFocus)` if focus active; else `Allowed` | `Denied(DuringActiveFocus)` if focus active; else `Allowed` |
     | **`Always`** | `RequiresConfirmation` | `RequiresFriction { wait_secs: 60 }` | 24h cooldown (`RequiresCooldown(86_400)` → `CooldownPending` → `Allowed` at `unlocks_at_utc`; `request_l3_unlock` / `cancel_l3_unlock`) |
     | **`Detox`** *(active)* | `RequiresConfirmation` | `RequiresFriction { wait_secs: 60 }` | `Denied(DetoxIrreversibleUntilExpiry { remaining_secs })` until `ends_at_utc` (`Allowed` once expired) |
     | **`Quota`** | `RequiresConfirmation` | `Denied(QuotaLockedUntilReset)` if exhausted (`0s`); else `RequiresFriction(60)` | `Denied(QuotaLockedUntilReset)` if exhausted (`0s`); else 24h cooldown |

3. **Declarative `hosts` & App Watch Reconciliation:**
   - Every state transition (`BeginSession`, `FinishToBreak`, `SkipBreak`, `StopSession`), pass activation/revocation/expiry, config save, startup boot, and exit evaluates `compute_effective_block_set(&config.block_rules, &ctx, &active_passes)` (or `compute_persistent_block_set` on shutdown) and calls `ActiveLockGuard::reconcile_blocks` (never subtracting `L3` allowlist entries from `EffectiveBlockSet`), leaving untouched user lines and keeping `Always`/`Detox`/`Quota` entries active seamlessly. Foreground window watching queries `evaluate_window_with_effective_blocks`.

4. **Strict Precedence (`Deny > Allow`) over `L3` Vault Allowlist:**
   - All window/process and domain evaluation follows three immutable levels (`evaluate_window_with_effective_blocks` in `crates/hyperlock-core/src/blocking.rs` and `BlockerEngine` in `blocker.rs`):
     1. **Level 1 — Explicit Active Block (`EffectiveBlockSet`):** If a target matches any active rule (`Always`, unexpired `Detox`, closed `Quota` without an active pass, or `DuringFocus` during `Focus`/`Flow`), it is **always blocked** regardless of whether it also appears in **L3 Vault Allowlist** (`l3_allowlist`), across every phase (`Focus`, `Break`, `Idle`) and every lock level (`L1`, `L2`, `L3`). App matching compares normalized lowercase names stripping trailing `.exe` suffixes.
     2. **Level 2 — `L3` Vault (only during `Focus`/`Flow` at `LockLevel::Level3`):** Anything *not* blocked at Level 1 is permitted only if it belongs to `l3_allowlist` or protected OS shell / Hyperlock processes; everything else is blocked.
     3. **Level 3 — Rest (`Idle`, `Break`, `L1`, `L2`):** Anything not blocked at Level 1 is permitted; `l3_allowlist` never grants exemptions against Level 1 blocks.
   - **Configurator Conflict Warnings (`find_allowlist_conflicts`):** Adding or keeping an item in the **L3 Vault Allowlist** card checks all enabled rules (expanding `preset_ids` + manual targets and honoring `excluded_domains` / `excluded_apps`, prioritizing persistent rules over `DuringFocus`) and surfaces an amber dismissable notice + per-item `"Blocked by <Rule>"` badge with tooltip explaining that explicit blocks always win.

4. **Quota Ledger, Pass Lifecycle & Operational Persistence (Phase 2):**
   - **Local Cycle Math (`blocking.rs`):** `compute_quota_cycle_start(now_utc, reset_hour, utc_offset_secs)` calculates the latest `reset_hour:00:00` boundary in local time (`chrono::Local` offset injected into pure functions); `rollover_quota_if_needed` resets `completed_focus_cycles` and `consumed_secs` strictly in place across daily boundaries. `DailyFixed` grants fixed minutes per cycle, while `EarnedByFocus` grants `(completed_focus_cycles / pomodoros_per_reward) * reward_minutes` capped at `daily_cap_minutes` on legitimate `TimerEvent::FocusCompleted` completions only (never on `Stop`).
   - **Temporal Pass Lifecycle & Refunds:** `start_pass` validates `rule.enabled`, `Quota` mode, `!is_focus_active`, `allow_during_breaks` during breaks, absence of an active pass, and clamps `actual_secs` to remaining daily balance. Entering `Focus`/`FlowExtension` (`revoke_passes_for_focus`), entering a disallowed break (`revoke_disallowed_passes_for_break`), manual end (`EndQuotaPass`), or clean exit (`Quit`) immediately revokes passes and refunds unused remaining seconds back to `consumed_secs` before persisting and reconciling `hosts`.
   - **Strictly Operational SQLite (`rule_quota_state` & `active_passes`):** Holds at most one mutable row per `rule_id` (`PRIMARY KEY`), overwritten on rollover with **zero daily history, streaks, or telemetry tables**. Startup prunes expired passes from SQLite and reconciles stale cycles cleanly.
   - **Selective `Idle`/Break App Watcher & Maintenance Loop:** `window_watcher_subscription` and `blocking_maintenance_subscription` (`5 s` interval) subscribe outside Focus **only** when persistent/quota apps are effectively blocked, an `ActivePass` is live, or a `Detox`/`Quota` rule is active — keeping zero idle overhead for users running only the default `DuringFocus` rule. Pass expirations emit a subtle OS notification and re-lock `hosts`.
    - **Rule Cards UI, Interactive Ratchet Guards & Tray Controls (Phase 3):**
      - **Settings → Blocking (`configurator.rs`, `blocking_ui.rs`):** Sober card-based UI (`shadcn/ui` Zinc Dark/Light solid surfaces) displaying every independent `BlockRule` (`DuringFocus`, `Always`, `Detox`, `Quota`) alongside a dedicated bottom card for the `L3` Vault allowlist. Cards default to collapsed showing linked category badges and effective target/exception summary (`N domains · M apps` plus `K exceptions` when > 0, never exposing internal category URLs); expanded cards organize into **Categories** (link/unlink category chips), **Manual domains & apps** (manual add, Open Apps radar, CSV/TXT import/export, real-time filtering above 15 manual domains, `25`-item pagination), and **Exceptions** (per-rule excluded domains/apps), plus live Detox expiry + `+24h` extension and current-cycle operational Quota status (`DailyFixed` / `EarnedByFocus` remaining minutes, today's completed focus cycles, `Open pass (Xm)` / live `End pass (MM:SS)` countdown) with zero historical logs, streaks, or telemetry.
      - **Ratchet Dispatcher (`app.rs`):** Every mutation is classified via `RuleMutation` / `classify_rule_edit_mutation` and checked against `evaluate_rule_mutation`: hardening changes (`AddTarget` including linking categories or removing exceptions) apply immediately; weakening changes (`RemoveTarget` including detaching categories or adding exceptions) route to real UI dialogs (`ConfirmL1` confirmation modal, `FrictionL2` 60 s countdown + paste-blocked confirmation phrase modal, `CooldownL3Request` / `CooldownL3Pending` 24 h cooldown request & cancel UI, or `Denied` notice banners for active focus, irreversible `L3` Detox, and exhausted `L2`/`L3` Quota). Deleting a rule cleans its operational SQLite rows (`rule_quota_state`, `active_passes`), and `default-focus` edits persist cleanly in `config.toml`.
      - **Floating Pill Invariant:** The `320 × 52 px` floating pill remains strictly unchanged with zero quota counters, badges, or extra pass controls.

6. **Global 10-Category Offline Presets Catalog (`crates/hyperlock-core/src/presets.rs`, `crates/hyperlock-core/data/presets/*.txt`):**
   - **100% Offline Externalized Catalog:** Ten global `.txt` domain lists (`adult`, `gambling`, `social`, `gaming`, `streaming`, `shopping`, `trading`, `news`, `messaging`, `dating`; 1,363 normalized root domains across North America, Europe, LATAM, and Asia plus 55 desktop process targets for `gaming`, `messaging`, and `streaming`) loaded once via `LazyLock` from external `presets/*.txt` files (outside PE `.rdata`) in priority order (`HYPERLOCK_PRESETS_DIR` → `<exe_dir>/presets` → `<exe_dir>/../share/hyperlock/presets` → `<exe_dir>/../Resources/presets` → dev manifest `data/presets`), falling back gracefully with an empty list + stderr warning if missing.
   - **Reference-Based `preset_ids` & Per-Rule Exceptions (`resolve_rule_targets`):** `BlockRule` stores category IDs in `preset_ids` alongside separate manual `domains`/`apps` and per-rule `excluded_domains`/`excluded_apps` (serialized with `skip_serializing_if = "Vec::is_empty"` and `#[serde(default)]` backward compatibility) rather than copying raw URLs into `config.toml`. `resolve_rule_targets` expands `preset_ids` + manual entries and subtracts that rule's exceptions before computing multi-rule unions in `compute_effective_block_set` and `compute_persistent_block_set` (so an exception in one rule never overrides another active rule blocking the same target).
   - **Unified Templates & Ratchet-Guarded Preset/Exception Actions:** Creating or editing a rule exposes multi-select category template chips with domain counts and localized tooltips (first new-rule selection pre-fills name, suggested `RuleMode`, and `LockLevel` without populating manual text inputs). Expanding an existing rule allows linking categories (`attach_preset_to_rule`, `AddTarget`), removing categories (`detach_preset_from_rule`, `RemoveTarget`), adding exceptions (`add_rule_exception_*`, `RemoveTarget`), and removing exceptions (`remove_rule_exception_*`, `AddTarget`).
   - **Duplicate Prevention, Exception Restoration & Cross-Rule Overlap Notices:** Both domains (`http://`/`https://`/`www.`/paths stripped) and app targets (lowercase with trailing `.exe` stripped via `normalize_app_target`) normalize uniformly across config rules, L3 Vault allowlist, and the Open Apps radar. Adding targets through `add_manual_target_to_rule` prevents duplicates against manual entries and attached categories (`CoveredByPreset`), automatically prunes redundant manual items when linking categories or saving `RuleEditorDraft` (`prune_manual_targets_covered_by_presets`) as well as on startup via `AppConfig::prune_redundant_manual_targets` (persisting cleaned `config.toml` once in `HyperlockApp::initialize`), restores excluded targets out of `excluded_*` as an immediate hardening step (`RestoredFromException`), and detects overlaps against other active persistent rules (`find_overlapping_rules`). Attempting to add an exception runs `validate_exception_addition` first to short-circuit `AlreadyExcluded` or `IsManualTarget` inputs before triggering `L1/L2/L3` friction.
   - **Single-Allocation `hosts` Assembly:** `apply_block_to_content` pre-allocates the exact output buffer (`String::with_capacity`) before emitting root + `www.` entries and writing atomically (`hosts` reconciler validated up to 1,000+ domains / 2,000+ entries).

7. **Phased Delivery Roadmap:**
   - **Phase 1 (Complete):** Core rule schema, idempotent `config.toml` migration (`default-focus`), pure deterministic `EffectiveBlockSet` + `L1/L2/L3` ratchet guards (`now_utc: i64` injection), declarative `hosts` reconciler, and persistent-rule exit preservation.
   - **Phase 2 (Complete):** Pure local-time quota ledger (`DailyFixed` / `EarnedByFocus`), pass clamping & unused-second refunds, operational SQLite tables (`rule_quota_state`, `active_passes`), selective `Idle`/Break app watcher, maintenance expiry loop, and timer lifecycle hooks.
   - **Phase 3 & Preset Catalog (Complete):** Multi-rule cards UI in **Settings → Blocking**, interactive `L1/L2/L3` ratchet dialogs (`60 s` friction + 24 h cooldown), conditional 1 s Configurator countdown subscription, discrete-event System Tray quick pass actions (`quota_start:` / `quota_end:`), and 10-category global presets catalog stored by `preset_ids` reference with `L1/L2/L3`-guarded per-rule exceptions.
   - **Phase A (`v0.5.0` — Onboarding & What's New):** Deterministic clean-install vs. upgrade detection via persisted `onboarding_completed` (`#[serde(default = "default_true")]` so legacy configs never trigger forced onboarding) and `last_seen_version: Option<String>` in `config.toml`; 100% opaque `580 × 520 px` 4-step guided tour (`FirstRun` & non-destructive `Replay`) with cycle mini-simulator, `320 × 52 px` bubble anatomy replica, optional blocking (`social`, `streaming`, `gaming`, `news` via `preset_ids` on `default-focus`), and non-blocking `hosts` helper check; plus offline-first **What's New** release link (`v<CARGO_PKG_VERSION>`), `Idle`-only bubble badge, dismissible Configurator banner, Settings → About buttons, and tray menu entry.

---

## 7. Cross-Platform Distribution & CI/CD (`.github/workflows/release.yml`)

Triggered automatically on `v*` tags (e.g., `v0.4.1`) or manually via `workflow_dispatch`, built with `RUSTFLAGS="-D warnings"`, `[profile.release]` (`opt-level = 3`, `lto = "thin"`, `strip = "none"`), and `Swatinem/rust-cache@v2`:

1. **Deterministic Asset & PE Metadata Export (`apps/hyperlock/build.rs`, `apps/hyperlock-helper/build.rs`):**
   - `winresource` remains isolated under `[target.'cfg(windows)'.build-dependencies]` and guarded with `#[cfg(target_os = "windows")]` so Linux and macOS builds compile cleanly. Both Windows binaries embed coherent `VS_VERSION_INFO` resources.
   - When `HYPERLOCK_EXPORT_ASSETS_DIR` is set, `apps/hyperlock/build.rs` exports `hyperlock.ico`, `icon_256.png`, `icon_512.png`, and `hyperlock.icns` into that directory for packaging steps.
2. **Platform Jobs:**
   - **`windows` (`windows-latest`):** Runs `cargo fmt --all --check`, `cargo test --workspace`, and `cargo build --release --workspace`; builds the Inno Setup installer (`Hyperlock-${VERSION}-windows-x64-setup.exe` via `packaging/windows/hyperlock.iss` targeting `{autopf}\Hyperlock` with `PrivilegesRequired=admin`, installing `presets\*.txt` to `{app}\presets`, safely cleaning legacy `%LOCALAPPDATA%\Hyperlock` binaries without touching `hyperlock.db` or `config.toml`, and migrating `HKCU\...\Run\Hyperlock`), and archives `hyperlock.exe`, `hyperlock-helper.exe`, `hyperlock.ico`, `presets/*.txt`, `LICENSE`, and `README.md` into `hyperlock-${TAG}-windows-x86_64.zip`.
   - **`linux` (`ubuntu-latest`):** Installs GTK3 / AppIndicator / X11 / Wayland / XScreenSaver / xdo / ALSA headers, verifies tests + `--release` build, and produces `hyperlock-${TAG}-linux-x86_64.tar.gz` (with `install.sh`, `presets/*.txt`, `hyperlock.desktop`, and `512px` icon) plus `hyperlock_${VERSION}_amd64.deb` (`dpkg-deb --build`, placing presets under `/usr/share/hyperlock/presets`).
   - **`macos` (`macos-latest`):** Compiles both `aarch64-apple-darwin` and `x86_64-apple-darwin`, constructs `Hyperlock.app` bundles (`CFBundleIdentifier: work.lexcard.hyperlock`, `LSUIElement: true`, `Contents/Resources/presets/*.txt`, ad-hoc `codesign --force --deep --sign -`), and packages `hyperlock-${TAG}-macos-aarch64.dmg` and `hyperlock-${TAG}-macos-x86_64.dmg` via `hdiutil create`.
   - **`publish`:** Downloads all artifacts, generates `SHA256SUMS.txt`, and publishes the GitHub Release via `softprops/action-gh-release@v2` including OS-specific installation instructions.
3. **Sync with `updater.rs`:** `select_asset_for_target` automatically selects the matching OS/arch artifact based on `std::env::consts::OS` and `std::env::consts::ARCH` (`aarch64` vs `x86_64` `.dmg`, Linux `.deb`/`.tar.gz`, Windows installer `.exe`/`.zip`).
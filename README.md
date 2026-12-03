<div align="center">
  <img src="docs/images/logo.png" alt="Hyperlock Logo" width="88" height="88" />
  <h1>Hyperlock</h1>
  <p><strong>Native Rust Pomodoro timer, Hyperfocus engine, and distraction blocker built for ADHD minds.</strong></p>

  <p>
    <a href="https://github.com/lexcard91/hyperlock/releases/latest">
      <img src="https://img.shields.io/github/v/release/lexcard91/hyperlock?style=flat-square&color=0D9488" alt="Latest Release" />
    </a>
    <a href="https://github.com/lexcard91/hyperlock/releases">
      <img src="https://img.shields.io/github/downloads/lexcard91/hyperlock/total?style=flat-square&color=2563EB&label=Downloads" alt="Total Downloads" />
    </a>
    <img src="https://img.shields.io/badge/Rust-100%25%20Native-orange?style=flat-square&logo=rust" alt="100% Native Rust" />
    <img src="https://img.shields.io/badge/UI-iced%20%2B%20wgpu-3B82F6?style=flat-square" alt="iced + wgpu" />
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/License-MIT-10B981?style=flat-square" alt="MIT License" />
    </a>
  </p>

  <p>
    <a href="https://github.com/lexcard91/hyperlock/releases/latest">Download Latest Release</a> ·
    <a href="#preview">Preview</a> ·
    <a href="#key-features">Key Features</a> ·
    <a href="#quick-install">Quick Install</a> ·
    <a href="#architecture">Architecture</a> ·
    <a href="SPEC.md">Technical Spec (SPEC.md)</a>
  </p>
</div>

---

## Preview

<div align="center">
  <p><strong>Unified Focus Bubble (320 × 52 px · Optional Always-On-Top)</strong></p>
  <img src="docs/images/focus-bubble.png" alt="Hyperlock Focus Bubble (320x52)" width="360" />
  <br /><br />
  <p><strong>Settings Window (Proportional Timeline · Heatmap · Strict Break)</strong></p>
  <img src="docs/images/configurator.png" alt="Hyperlock Settings Window" width="640" />
</div>

---

## Why Hyperlock?

Most timers break your momentum right when you enter **Flow** or punish you with broken streaks. **Hyperlock** is an ultra-lightweight desktop instrument — zero Electron, zero WebViews, zero cloud accounts — designed to work **with** your brain rather than against it:

- **Zero friction to start, smart friction to quit:** Start a focus block in under `16 ms` from the *Focus Bubble* and protect your attention with three progressive lock levels.
- **Anti-Time-Blindness:** A continuous GPU-rendered peripheral bar (`HorizonBar`) shifts colors by phase so you can feel time passing at a glance.
- **Quiet System Tray residence:** Lives next to your clock without cluttering your taskbar or Dock.

---

## Key Features

### 🫧 Unified Focus Bubble & 9 Screen Anchors
- **Fixed floating pill (`320 × 52 px`):** Keeps the exact same footprint across Idle, Decision, and Active states with zero visual layout jumps.
- **9 positions with live desktop preview:** Pick any of the 4 corners, top/bottom center, left/right middle, or `Auto` from **Appearance** using live preview cards.
- **Configurable Always-On-Top:** Enable from startup or toggle pinning in one click.
- **Quick interactions:** Click the clock to toggle `MM:SS` / `MM`, or scroll the mouse wheel to cycle presets (`5m`, `15m`, `25m`, `45m`, `∞ Flow`).

### ⚡ Chained Pomodoro + Hyperfocus (`Flow`)
- **Full 4-block cycles:** Automatically chains short breaks after blocks 1–3 and a long break after block 4, plus a one-click **Pomodoro (25/5/15)** preset.
- **3 End-of-Focus behaviors:**
  - **Ask in pill** *(default)*: Choose between taking a break or extending with `+ Flow`. If **3 minutes** pass with no click while recent input is detected, Hyperlock automatically transitions into **Hyperfocus** so your rhythm stays intact.
  - **Auto-Break:** Immediately releases blocks and starts the scheduled break.
  - **Auto-Flow:** Continues counting upward (`+00:01`) until hitting the configurable **Circuit Breaker** safety limit.

### 🛡️ UAC-Free Web Blocking, Live App Radar & Crash Resilience
- **UAC-free Windows service:** `HyperlockHelper` manages domain blocks over a secured Named Pipe with atomic writes (`fsync` + transient AV/DNS lock retries), temp-file cleanup, and automatic recovery on startup, `Drop`, or sudden shutdown.
- **Live open-window radar & Quick Packs:** Inspect open windows to block or allow apps in one click, apply built-in packs (*Social Media*, *Video & Streaming*, *News*, *Games*), and import/export `.txt` & `.csv` rule lists.
- **3-level Friction Curtain (triggered by blocked targets or pressing `Stop`):**
  - **L1 (Soft):** 10-second mindful pause + brief reason prompt.
  - **L2 (Firm):** 40-character manual typing challenge avoiding ambiguous glyphs (`0/O/1/I/l`), with paste disabled.
  - **L3 (Vault / Strict Allowlist):** Allows only approved essentials and enforces a 180-second cooldown before unlocking.

### ☕ Strict Break Mode
- Detects global mouse or keyboard activity without elevated privileges during breaks.
- After a `15 s` grace period, resets the break timer to ensure a real rest (while still keeping manual `Skip` available when genuinely needed).

### 🔕 Smart System Mute + Built-in Rust Chimes
- **Never interrupts music or calls:** On Windows, mutes only the **Windows System Sounds** audio session via **Core Audio** (`IAudioSessionManager2`) and restores the previous mute state cleanly (with disk snapshot recovery after hard exits).
- **In-memory synthesized chimes:** Built-in PCM/WAV chimes (`44.1 kHz`) play on Hyperlock's own audio stream even while system alerts are muted, paired with silent native notifications.

### 🎨 Native Glass UI, Multi-Language, Themes & State Palettes
- **Native Translucency:** Acrylic / Mica on Windows 11, Vibrancy on macOS, and crisp translucent glass on Linux.
- **Multi-language (`System` / `Español` / `English`):** Automatically detects OS locale at startup and switches live from **Appearance** (updates all 4 windows, tray menu, notifications, and Friction Curtain).
- **Visual themes:** `System`, `Light`, `Paper`, `Nord`, `Midnight`, and `Dark`.
- **State color profiles:** `Standard`, **`Heatmap`** (red → orange → yellow → green progression toward Hyperfocus), high-contrast `Monochrome`, and `Custom` with quick swatches.

### 🧠 Instant Brain Dump & Built-in Auto-Updater
- **Global capture hotkey (`Control+Shift+Space` configurable):** Jot down intrusive thoughts into `~/Hyperlock/brain-dump.md` in two seconds without breaking flow.
- **Built-in updater & diagnostics:** Checks **GitHub Releases** on launch and every 4 hours, notifies on new releases, downloads and launches platform installers directly from the app, and provides pre-filled anonymous diagnostic reports.

### 🔌 Integrations (Outgoing Webhooks & Bidirectional MQTT)
- **Decoupled Event Architecture (`EventSink` / `MultiEventSink`):** Emits structured JSON payloads (`focus_started`, `flow_entered`, `break_started`, `strict_break_reset`, `session_completed`, `session_stopped`, `brain_dump_saved`) asynchronously without ever blocking `TimerEngine` or the UI.
- **Outgoing Webhooks:** Strictly opt-in HTTP `POST` delivery configured in **Settings → Integrations** with URL validation, masked `Authorization: Bearer` headers, per-event filtering, a 3-second timeout, and inline test-event feedback.
- **Bidirectional MQTT + Home Assistant Auto-Discovery:** Strictly opt-in (`0 ms` startup overhead when disabled) MQTT bridge with LWT `availability` (`online`/`offline`), retained `phase`, `block_index`, and `last_event` sensors, plus Home Assistant action buttons (`Start Focus`, `Start Flow`, `Extend Flow`, `Finish to Break`, `Skip Break`, `Stop`) to trigger or stop focus sessions from automations and hardware controls.

---

## Quick Install

Download the package for your operating system from [**GitHub Releases**](https://github.com/lexcard91/hyperlock/releases/latest):

### Windows (`x86_64`)
1. Download **`Hyperlock-<version>-windows-x64-setup.exe`** (recommended; supported by the built-in auto-updater) or the portable archive `hyperlock-v<version>-windows-x86_64.zip`.
2. Launch **Hyperlock** (runs quietly in the System Tray next to your clock).
3. *(Recommended)* Open **Settings → Blocking** and click **Enable service** once to enable UAC-free web blocking.

### Linux (`x86_64`)
- **Debian / Ubuntu (`.deb`):**
  ```bash
  sudo apt install ./hyperlock_<version>_amd64.deb
  ```
- **Universal tarball (`.tar.gz`):**
  ```bash
  tar -xzf hyperlock-v<version>-linux-x86_64.tar.gz
  cd hyperlock-v<version>-linux-x86_64
  ./install.sh
  ```
  *(Installs binaries to `~/.local/bin`, the `512px` icon, and the desktop entry to `~/.local/share/applications`.)*

### macOS (`Apple Silicon` / `Intel`)
1. Download `hyperlock-v<version>-macos-aarch64.dmg` (Apple Silicon) or `hyperlock-v<version>-macos-x86_64.dmg` (Intel).
2. Open the disk image and drag `Hyperlock.app` into **Applications**.
3. Because this open-source app is ad-hoc signed without paid Apple notarization, open it the first time **without needing Terminal**:
   - **Right-click (or `Ctrl` + click) → Open** on `Hyperlock.app` in *Applications*, or
   - Go to **System Settings → Privacy & Security** and click **"Open Anyway"**.
   - *(Optional Terminal alternative: `xattr -cr /Applications/Hyperlock.app`)*

---

## Architecture

Structured as a **100% Native Rust** Cargo Workspace (`edition = "2021"`), with zero `.unwrap()` calls in production paths and guaranteed lock recovery (`Drop` + `ctrlc` + on-disk state recovery):

| Crate / App | Responsibility |
| :--- | :--- |
| [`apps/hyperlock`](apps/hyperlock) | GPU UI in `iced` + `wgpu`, Focus Bubble, Settings, Friction Curtain, Brain Dump, Webhooks, MQTT (Home Assistant), ES/EN i18n, themes, and auto-updater. |
| [`apps/hyperlock-helper`](apps/hyperlock-helper) | Windows System Service (`HyperlockHelper`) and privileged CLI for UAC-free hosts blocking over Named Pipes. |
| [`crates/hyperlock-core`](crates/hyperlock-core) | State machine (`TimerEngine`), decoupled `EventSink`/`MultiEventSink` contract, block chaining, strict break mode, `BlockerEngine`, and Brain Dump writer. |
| [`crates/hyperlock-config`](crates/hyperlock-config) | Typed configuration (`config.toml`), `[integrations.webhook]` & `[integrations.mqtt]`, language/theme preferences, anchors, and SQLite persistence (`rusqlite`). |
| [`crates/hyperlock-platform`](crates/hyperlock-platform) | Native OS adapters (`PlatformProvider`) for Windows, macOS, and Linux: Core Audio, `chime.rs`, idle detection, window radar, and `ActiveLockGuard`. |

For full technical details, see [`SPEC.md`](SPEC.md).

---

## Build from Source

Requires [stable Rust](https://rustup.rs/).

```bash
# Check formatting, strict lints, and run all tests
cargo fmt --all --check
cargo test --workspace

# Build optimized release binaries
cargo build --release --workspace
```

---

<div align="center">
  <sub>Licensed under <a href="LICENSE">MIT</a> · Built in Rust to protect your focus.</sub>
</div>

<div align="center">
  <img src="docs/images/logo.png" alt="Hyperlock Logo" width="88" height="88" />
  <h1>Hyperlock</h1>
  <p><strong>Protect your hyperfocus. Beat time blindness. Stop losing hours to "just one quick tab."</strong></p>
  <p>A distraction blocker & adaptive focus timer engineered for ADHD and deep-work brains — zero accounts, zero subscriptions, 100% native performance for Windows, macOS & Linux.</p>

  <p>
    <a href="https://github.com/lexcard91/hyperlock/releases/latest">
      <img src="https://img.shields.io/badge/Download-Latest%20Release-0D9488?style=for-the-badge&logo=github" alt="Download Latest Release" />
    </a>
  </p>

  <p>
    <a href="https://github.com/lexcard91/hyperlock/releases/latest">
      <img src="https://img.shields.io/github/v/release/lexcard91/hyperlock?style=flat-square&color=0D9488" alt="Latest Release" />
    </a>
    <a href="https://github.com/lexcard91/hyperlock/releases">
      <img src="https://img.shields.io/github/downloads/lexcard91/hyperlock/total?style=flat-square&color=2563EB&label=Downloads" alt="Total Downloads" />
    </a>
    <img src="https://img.shields.io/badge/Platforms-Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-475569?style=flat-square" alt="Windows, macOS, Linux" />
    <img src="https://img.shields.io/badge/Rust-100%25%20Native-orange?style=flat-square&logo=rust" alt="100% Native Rust" />
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/License-MIT-10B981?style=flat-square" alt="MIT License" />
    </a>
  </p>

  <p>
    <a href="#quick-install"><strong>Install in 60 Seconds</strong></a> ·
    <a href="#stop-fighting-your-brain">Why Hyperlock</a> ·
    <a href="#preview">Screenshots</a> ·
    <a href="#for-developers">Developers & SPEC</a>
  </p>
</div>

---

## Stop Fighting Your Brain

Most focus timers were designed for people who never hyperfocus—and they break right when you need them most:
- A harsh Pomodoro alarm snaps you out of deep work just when everything clicks.
- Soft blockers fold the second boredom hits and your hand opens a distracting tab.
- "Helpful" focus modes mute your music or calls alongside system alerts.
- Bloated Electron timers burn RAM and clutter your taskbar.

**Hyperlock flips the script.** It stays tucked quietly inside your System Tray, launches a focus block in under `16 ms`, keeps distractions genuinely locked behind smart friction, and **adapts to your momentum** instead of interrupting it.

---

## Preview

<div align="center">
  <p><strong>Stay aware of time without clutter — Unified Focus Bubble (320 × 52 px · Always-On-Top option)</strong></p>
  <img src="docs/images/focus-bubble.png" alt="Hyperlock Focus Bubble (320x52)" width="360" />
  <br /><br />
  <p><strong>Clean visual controls — Zero-bloat Settings (Timeline · Blocklists · Themes · Integrations)</strong></p>
  <img src="docs/images/configurator.png" alt="Hyperlock Settings Window" width="640" />
</div>

---

## Built for Real-World Focus Struggles

| Your Problem | How Hyperlock Solves It |
| :--- | :--- |
| **"An alarm killed my best hour of Flow."** | **Adaptive Flow Mode + Soft Nudges:** Pick *Ask*, *Break*, or *Auto-Flow* when focus ends. Keep momentum with **Flowtime proportional breaks** (`1:5`, `1:4`, `1:3`), optional **soft inline Flow nudges** (`30m / 35m / 45m`), friction-free `Stop` once inside Flow, and **local Passive Reading detection** (RAM-only, zero camera or activity logs) so reading PDFs/docs never cuts Auto-Flow short—while pausing safely if you lock your PC. |
| **"I bypass blockers the moment boredom hits."** | **3-Level Friction Curtain + UAC-Free Blocking:** Trying to open a blocked site/app or hit `Stop` during base focus triggers real effort: **L1** (10s pause + reason), **L2** (40-character unpasteable typing challenge), or **L3** (strict allowlist + 180s cooldown). On Windows, `HyperlockHelper` enforces web blocks cleanly without repeated UAC prompts. |
| **"Time vanishes until hours are gone."** | **Cure Time Blindness:** Drag the floating **Focus Bubble** (`320 × 52 px`) freely across multi-monitor setups with **6-point magnetic edge snapping**, scroll-wheel presets (`5m / 15m / 25m / 45m / ∞ Flow`), and a peripheral `3 px` **`HorizonBar`** flush along the bottom edge that shifts color (`Standard` or `Heatmap`) so you *feel* time passing at a glance. |
| **"Focus mode muted my music or meetings."** | **Silence Alerts, Keep Your Audio:** On Windows Core Audio, Hyperlock mutes *only* the **Windows System Sounds** session—leaving Spotify, music, and voice calls untouched—while playing subtle built-in completion chimes. |
| **"Random thoughts hijack my focus."** | **2-Second Brain Dump (`Ctrl+Shift+Space`):** Capture intrusive thoughts straight to `~/Hyperlock/brain-dump.md` from anywhere without switching windows or losing momentum. |
| **"My breaks aren't real breaks—or never end."** | **Configurable Strict Break Protection:** Choose between **Reset timer** (restarts the countdown on global input past `15 s`) or **Gentle reminder** (keeps your break countdown intact with a subtle amber notice so quick replies don't wipe out your rest), plus an emergency `Skip` button. |
| **"I want my desk setup to react automatically."** | **Webhooks & Home Assistant Ready:** Send async HTTP `POST` webhooks or connect bidirectionally via **MQTT + Home Assistant Auto-Discovery** to turn desk lights red during focus, flash on break, or trigger/stop sessions from hardware buttons and automations. |

---

## Why Users Switch to Hyperlock

- **Zero Guilt, Zero Cloud Lock-in:** No logins, no broken-streak shame, no camera, no activity telemetry. Your settings, session records, blocklists, and Brain Dump live strictly on your device.
- **Speaks Your Language:** Automatic OS language detection with instant switching between **English** and **Español** across every window and tray menu.
- **Looks Native Everywhere:** Translucent glass aesthetics (`System`, `Light`, `Paper`, `Nord`, `Midnight`, `Dark`) with consistent `8 px` pill geometry and zero taskbar or Dock clutter.
- **Always Up to Date:** Built-in GitHub Releases checker notifies you and launches the native installer right from **Settings → About**.

---

## Quick Install

Grab the installer for your OS from [**GitHub Releases**](https://github.com/lexcard91/hyperlock/releases/latest):

### Windows (`x86_64`)
1. Download **`Hyperlock-<version>-windows-x64-setup.exe`** *(recommended — supports one-click in-app updates)* or the portable ZIP `hyperlock-v<version>-windows-x86_64.zip`.
2. Open **Hyperlock** (look for it quietly sitting in your System Tray next to the clock).
3. *(Recommended)* Open **Settings → Blocking** and click **Enable service** once so web blocking runs seamlessly without UAC prompts.

### macOS (`Apple Silicon` & `Intel`)
1. Download `hyperlock-v<version>-macos-aarch64.dmg` (M1/M2/M3/M4) or `hyperlock-v<version>-macos-x86_64.dmg` (Intel).
2. Drag `Hyperlock.app` into **Applications**.
3. First-launch note *(open-source ad-hoc signature without paid Apple notarization)*:
   - **Right-click (or `Ctrl` + click) → Open** on `Hyperlock.app`, or go to **System Settings → Privacy & Security → Open Anyway** *(no Terminal needed)*.
   - *(Optional Terminal method: `xattr -cr /Applications/Hyperlock.app`)*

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
  *(Installs binaries to `~/.local/bin`, icon, and desktop shortcut to `~/.local/share/applications`.)*

> **Ready to reclaim your focus?** [**Download the latest release now →**](https://github.com/lexcard91/hyperlock/releases/latest)

---

## For Developers

Hyperlock is built as a **100% Native Rust** Cargo workspace (`edition = "2021"`), with zero `.unwrap()` calls in production paths and guaranteed hosts/DND cleanup via `Drop`, `ctrlc`, and crash recovery.

| Crate / App | Responsibility |
| :--- | :--- |
| [`apps/hyperlock`](apps/hyperlock) | GPU UI in `iced` + `wgpu`, Focus Bubble (free drag + magnetic snap), Settings, Friction Curtain, Brain Dump, Webhooks, MQTT (Home Assistant), ES/EN i18n, themes, and auto-updater. |
| [`apps/hyperlock-helper`](apps/hyperlock-helper) | Windows System Service (`HyperlockHelper`) and privileged CLI for UAC-free hosts blocking over Named Pipes. |
| [`crates/hyperlock-core`](crates/hyperlock-core) | State machine (`TimerEngine`), Flowtime proportional breaks, extended-Flow nudges, configurable strict break modes, presence-aware `AutoFlow`, `EventSink`/`MultiEventSink`, `BlockerEngine`, and Brain Dump writer. |
| [`crates/hyperlock-config`](crates/hyperlock-config) | Typed configuration (`config.toml`), `[integrations.webhook]` & `[integrations.mqtt]`, language/theme preferences, placement, and local SQLite persistence (`rusqlite`). |
| [`crates/hyperlock-platform`](crates/hyperlock-platform) | Native OS adapters (`PlatformProvider`) for Windows, macOS, and Linux: multi-monitor work areas & `snap.rs`, local RAM-only `presence.rs`, Core Audio, `chime.rs`, idle detection, window radar, and `ActiveLockGuard`. |

```bash
# Verify formatting & workspace tests
cargo fmt --all --check
cargo test --workspace

# Build optimized native binaries
cargo build --release --workspace
```

For full technical details, see [`SPEC.md`](SPEC.md) · Upcoming ideas in [`BACKLOG.md`](BACKLOG.md).

---

<div align="center">
  <sub>Licensed under <a href="LICENSE">MIT</a> · Built in native Rust to protect your best focus.</sub>
</div>

<div align="center">
  <img src="docs/images/logo.png" alt="Hyperlock Logo" width="88" height="88" />
  <h1>Hyperlock</h1>
  <p><strong>Temporizador Pomodoro, motor de Hiperfoco y bloqueador de distracciones en Rust nativo, diseñado para mentes TDAH.</strong></p>

  <p>
    <a href="https://github.com/lexcard91/hyperlock/releases/latest">
      <img src="https://img.shields.io/github/v/release/lexcard91/hyperlock?style=flat-square&color=0D9488" alt="Latest Release" />
    </a>
    <a href="https://github.com/lexcard91/hyperlock/releases">
      <img src="https://img.shields.io/github/downloads/lexcard91/hyperlock/total?style=flat-square&color=2563EB&label=Descargas" alt="Total Downloads" />
    </a>
    <img src="https://img.shields.io/badge/Rust-100%25%20Nativo-orange?style=flat-square&logo=rust" alt="100% Native Rust" />
    <img src="https://img.shields.io/badge/UI-iced%20%2B%20wgpu-3B82F6?style=flat-square" alt="iced + wgpu" />
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/License-MIT-10B981?style=flat-square" alt="MIT License" />
    </a>
  </p>

  <p>
    <a href="https://github.com/lexcard91/hyperlock/releases/latest">Descargar última versión</a> ·
    <a href="#vista-previa">Vista previa</a> ·
    <a href="#caracter%C3%ADsticas-principales">Características</a> ·
    <a href="#arquitectura">Arquitectura</a> ·
    <a href="SPEC.md">Especificación técnica (SPEC.md)</a>
  </p>
</div>

---

## Vista previa

<div align="center">
  <p><strong>Focus Bubble unificado (320 × 52 px · Always-On-Top opcional)</strong></p>
  <img src="docs/images/focus-bubble.png" alt="Focus Bubble real de Hyperlock (320x52)" width="360" />
  <br /><br />
  <p><strong>Configurador (Línea de tiempo proporcional · Heatmap · Descanso estricto)</strong></p>
  <img src="docs/images/configurator.png" alt="Configuración de Hyperlock en vivo" width="640" />
</div>

---

## ¿Por qué Hyperlock?

La mayoría de los temporizadores rompen tu concentración cuando entras en **Flow** o te castigan con rachas perdidas. **Hyperlock** es un instrumento de escritorio ultraligero —sin Electron, sin WebViews ni cuentas en la nube— pensado para trabajar **con** tu cerebro y no en su contra:

- **Cero fricción para empezar, fricción inteligente para rendirte:** Inicia un bloque en menos de `16 ms` desde el *Focus Bubble* y protege tu atención con tres niveles progresivos de cerrojo.
- **Anti-ceguera temporal (*Anti-Time-Blindness*):** Una barra periférica continua en GPU (`HorizonBar`) cambia de color según la fase actual para que percibas el paso del tiempo de un vistazo.
- **Residencia silenciosa en bandeja del sistema:** Vive junto al reloj sin ocupar espacio en la barra de tareas ni en el Dock.

---

## Características principales

### 🫧 Focus Bubble unificado y 9 puntos de anclaje
- **Píldora flotante fija (`320 × 52 px`):** Mantiene exactamente el mismo tamaño en reposo, decisión o sesión activa para evitar saltos visuales en pantalla.
- **9 posiciones con vista previa de escritorio:** Elige en **Apariencia** entre las 4 esquinas, centros superior/inferior, laterales centrados o `Auto`, mediante tarjetas visuales en tiempo real.
- **Siempre visible configurable (`Always On Top`):** Actívalo desde el inicio o fíjalo al instante con un clic.
- **Interacción rápida:** Alterna `MM:SS` / `MM` con clic o recorre presets (`5m`, `15m`, `25m`, `45m`, `∞ Flow`) con la rueda del mouse.

### ⚡ Pomodoro encadenado + Hiperfoco (`Flow`)
- **Ciclos completos de 4 bloques:** Encadena automáticamente descansos cortos tras los bloques 1–3 y descanso largo tras el bloque 4, más preset de un clic **Pomodoro (25/5/15)**.
- **3 modos al terminar el bloque:**
  - **Preguntar en la píldora** *(por defecto)*: Decide si tomar descanso o pasar a `+ Flow`. Si pasan **3 minutos** sin respuesta y detecta actividad reciente, continúa automáticamente en **Hiperfoco** para no cortar tu ritmo.
  - **Descanso automático:** Libera bloqueos e inicia el descanso correspondiente al instante.
  - **Auto-Flow:** Extiende el tiempo en modo `+00:01` hasta el límite de seguridad (*Circuit Breaker*).

### 🛡️ Bloqueo Web sin UAC, Radar de Apps y Resiliencia ante cierres
- **Servicio Windows sin prompts UAC repetitivos:** `HyperlockHelper` gestiona el bloqueo de dominios mediante Named Pipe seguro, con escritura atómica (`fsync` + reintentos ante bloqueos de caché DNS/antivirus), limpieza de temporales y recuperación automática tanto al iniciar el servicio/app como ante `Drop` o cierre brusco/apagón.
- **Radar de apps abiertas y Quick Packs:** Detecta ventanas activas en vivo para bloquearlas o permitirlas en un clic, además de incluir paquetes rápidos (*Redes sociales*, *Video y streaming*, *Noticias*, *Juegos*) e importación/exportación `.txt` y `.csv`.
- **Cortina de Fricción en 3 niveles (tanto al abrir distracciones como al pulsar `Stop`):**
  - **L1 (Suave):** Pausa de 10 segundos y registro breve del motivo.
  - **L2 (Estándar):** Reto tipográfico de 40 caracteres sin caracteres ambiguos (`0/O/1/I/l`), con bloqueo de pegado.
  - **L3 (Estricto / Allowlist):** Solo permite apps y sitios esenciales; exige esperar 180 segundos para detener.

### ☕ Modo Descanso Estricto
- Detecta actividad global de mouse o teclado sin privilegios elevados mientras estás en descanso.
- Tras un periodo de gracia de `15 s`, reinicia el temporizador de descanso para asegurar una pausa real (conservando la salida de emergencia manual cuando sea necesaria).

### 🔕 Silencio inteligente de sistema + Timbres propios en Rust
- **No corta tu música ni tus llamadas:** En Windows silencia exclusivamente la sesión de **sonidos del sistema** mediante **Core Audio** (`IAudioSessionManager2`) y la restaura automáticamente al terminar (con recuperación en disco tras cierres forzados).
- **Avisos sonoros sintetizados en memoria:** Timbres propios en PCM/WAV (`44.1 kHz`) sin dependencias pesadas que suenan en tu sesión propia incluso con las alertas de Windows silenciadas, junto con notificaciones silenciosas.

### 🎨 Cristal nativo, temas, idioma y paletas semánticas
- **Estética Translúcida Nativa:** Efecto Acrylic / Mica en Windows 11, Vibrancy en macOS y cristal translúcido en Linux.
- **Multilenguaje (`Sistema` / `Español` / `English`):** Detección automática del idioma del sistema operativo al iniciar y cambio en caliente desde **Apariencia** (actualiza ventanas, menú del tray, notificaciones y Cortina de Fricción).
- **Temas visuales:** `Sistema`, `Claro`, `Papel`, `Nord`, `Medianoche` y `Oscuro`.
- **Perfiles de color por estado:** `Estándar`, **`Heatmap`** (progresión ordenada rojo → naranja → amarillo → verde hacia el hiperfoco), `Monocromático` de alto contraste y `Personalizado` con muestras rápidas.

### 🧠 Brain Dump instantáneo y Actualizaciones automáticas
- **Captura rápida con atajo global (`Ctrl+Shift+Space` configurable):** Anota cualquier idea intrusiva en `~/Hyperlock/brain-dump.md` en dos segundos sin abandonar tu sesión.
- **Actualizador integrado:** Comprueba nuevas versiones en **GitHub Releases** al iniciar y cada 4 horas (con respaldo sin límite de API), notifica al instante y permite descargar e instalar directamente desde la app.

---

## Instalación rápida

Descarga el paquete para tu sistema operativo desde [**GitHub Releases**](https://github.com/lexcard91/hyperlock/releases/latest):

### Windows (`x86_64`)
1. Descarga el instalador **`Hyperlock-<version>-windows-x64-setup.exe`** (recomendado; compatible con descarga e instalación automática desde la app) o el paquete portable `hyperlock-v<version>-windows-x86_64.zip`.
2. Ejecuta **Hyperlock** (aparecerá en la bandeja del sistema junto al reloj).
3. *(Opcional recomendado)* Ve a **Configuración → Bloqueos** y activa el **Servicio de bloqueo web (sin UAC)** para evitar avisos de administrador en cada sesión.

### Linux (`x86_64`)
- **Debian / Ubuntu (`.deb`):**
  ```bash
  sudo apt install ./hyperlock_<version>_amd64.deb
  ```
- **Instalación universal (`.tar.gz`):**
  ```bash
  tar -xzf hyperlock-v<version>-linux-x86_64.tar.gz
  cd hyperlock-v<version>-linux-x86_64
  ./install.sh
  ```
  *(Instala los binarios en `~/.local/bin`, el ícono de `512px` y la entrada de escritorio en `~/.local/share/applications`.)*

### macOS (`Apple Silicon` / `Intel`)
1. Descarga `hyperlock-v<version>-macos-aarch64.dmg` (Apple Silicon) o `hyperlock-v<version>-macos-x86_64.dmg` (Intel).
2. Abre la imagen y arrastra `Hyperlock.app` hacia **Aplicaciones**.
3. Al tratarse de una app open-source sin notarización de pago de Apple, la primera vez ábrela **sin usar Terminal**:
   - Haz **clic derecho (o `Ctrl` + clic) → Abrir** sobre `Hyperlock.app` dentro de *Aplicaciones*, o
   - Si macOS muestra el aviso de desarrollador no verificado, abre **Ajustes del Sistema → Privacidad y seguridad** y pulsa **"Abrir de todas formas"**.
   - *(Opcional en Terminal: `xattr -cr /Applications/Hyperlock.app`)*

---

## Arquitectura

Proyecto estructurado como Cargo Workspace en **Rust puro** (`edition = "2021"`), con cero `.unwrap()` en rutas de producción y recuperación garantizada ante cierres inesperados (`Drop` + `ctrlc` + recuperación de estado en disco):

| Crate / App | Responsabilidad |
| :--- | :--- |
| [`apps/hyperlock`](apps/hyperlock) | Interfaz gráfica GPU en `iced` + `wgpu`, Focus Bubble, Configurador, Cortina de Fricción, Brain Dump, temas y auto-actualizador. |
| [`apps/hyperlock-helper`](apps/hyperlock-helper) | Servicio de sistema en Windows (`HyperlockHelper`) y CLI para bloqueo web seguro vía Named Pipe sin UAC repetitivo. |
| [`crates/hyperlock-core`](crates/hyperlock-core) | Máquina de estados (`TimerEngine`), encadenamiento de bloques, descanso estricto, `BlockerEngine` y Brain Dump. |
| [`crates/hyperlock-config`](crates/hyperlock-config) | Configuración tipada (`config.toml`), paletas, anclajes y persistencia local en SQLite (`rusqlite`). |
| [`crates/hyperlock-platform`](crates/hyperlock-platform) | Abstracción nativa (`PlatformProvider`) para Windows, macOS y Linux: Core Audio, `chime.rs`, inactividad global, radar de ventanas y `ActiveLockGuard`. |

Para conocer todos los detalles técnicos, consulta [`SPEC.md`](SPEC.md).

---

## Compilar desde el código fuente

Requiere [Rust estable](https://rustup.rs/).

```bash
# Verificar formato, compilación estricta y tests
cargo fmt --all --check
cargo test --workspace

# Compilar binarios optimizados
cargo build --release --workspace
```

---

<div align="center">
  <sub>Licencia <a href="LICENSE">MIT</a> · Hecho en Rust para proteger tu atención.</sub>
</div>

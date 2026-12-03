# G27 Studio (Rust) — Logitech G27 to PS5 / Chiaki-ng Bridge

[![Windows](https://img.shields.io/badge/OS-Windows%2010%2F11%20x64-0078D6?logo=windows)](https://github.com/aaron09aa/g27-studio-rust)
[![Rust](https://img.shields.io/badge/Engine-Rust%20250%20Hz-DEA584?logo=rust)](https://www.rust-lang.org/)
[![Tauri v2](https://img.shields.io/badge/UI-Tauri%20v2%20%2B%20React-24C8DB?logo=tauri)](https://v2.tauri.app/)
[![License: MIT](https://img.shields.io/badge/License-MIT-4EE0B5.svg)](LICENSE)

> **Español:** Lee la documentación completa en español en [README.es.md](README.es.md).

**G27 Studio (Rust)** is a lightweight, native Windows desktop app that turns your **Logitech G27** (and compatible Logitech wheels like G25 / DFGT) into a virtual **Xbox 360 controller (ViGEmBus)** tailored for **PS5 / PS4 Remote Play via Chiaki-ng** — featuring **simultaneous permanent centering spring + proportional force feedback vibration**, a safe **Touchpad click shortcut**, **Right Stick button mapping**, and a **photorealistic interactive dashboard**.

<p align="center">
  <img src="src/assets/g27-wheel.jpg" alt="Logitech G27 interactive steering wheel visual" width="320" />
  &nbsp;&nbsp;&nbsp;&nbsp;
  <img src="src/assets/dualsense.jpg" alt="DualSense interactive controller overlay" width="420" />
</p>

---

## Why G27 Studio instead of XOutput / x360ce?

| Feature | G27 Studio (Rust) | XOutput / x360ce |
|---|---|---|
| **Simultaneous Centering Spring + Rumble FFB** | Yes (0–20 spring + SDL2 DirectInput / Logitech SDK rumble) | Often loses centering or drops weak rumble |
| **Proportional Weak-Rumble Enhancement** | Yes (`raw^0.7` curve, 0 % threshold) | Basic / linear |
| **Chiaki-ng Touchpad (`T` key)** | Scoped strictly to foreground `chiaki-ng.exe` | Not built-in |
| **Right Stick via Wheel / Shifter Buttons** | Native support with diagonals & opposite-axis cancel | Limited / awkward |
| **Automatic Pedal Rest Calibration** | Handles both `0` and `65535` resting states in 1 click | Manual inversion |
| **Polling Rate & Architecture** | Dedicated **~250 Hz target Rust** thread (`timeBeginPeriod(1)`), lock-free rumble atomics | Legacy / heavier |
| **Privacy & Footprint** | 100 % offline, no accounts, ~10 MB native executable | Varies |

---

## Key Features

- **~250 Hz Target Native Rust Hardware Engine**: Reads axes/buttons via Windows `winmm` with 1 ms timer resolution, drives a virtual Xbox 360 gamepad via `vigem-client` (ViGEmBus), and handles rumble notifications with lock-free atomics. *(Note: actual effective latency still depends on Windows scheduling, Chiaki-ng, and Remote Play network latency.)*
- **Dual Force Feedback Engines (Spring + Controller Rumble)**: Automatic selection with **SDL2 DirectInput Haptic** (primary, using finite 1.5 s effect durations refreshed every 600 ms so effects expire if G27 Studio stops renewing them; this does not cover OS/driver freezes, Logitech SDK, or native autocentering) and **Logitech Gaming Software SDK** (fallback). Note that this translates the virtual controller's **two rumble channels + permanent centering spring**—not native steering telemetry from the game.
- **Photorealistic Interactive UI**:
  - Real-time rotating **Logitech G27** wheel with angle readout, gas/brake pedal meters, and visual rumble feedback.
  - Clickable **DualSense Midnight Black** layout: click any button on the live dashboard to bind a physical wheel/shifter button in 1 click, with live animated L3/R3 sticks, touchpad hotspot, and live rumble sparkline.
- **32 Physical Buttons & Axis Auto-Detection**: Bind directly from the live dashboard or manually in the Assignments tab.
- **Profiles & Resilient Atomic Persistence**: Saved locally in `%LOCALAPPDATA%\G27Studio\settings.json` (compatible with G27 Studio v1.x). Settings, mappings, and individual profiles are validated independently with automatic `settings.json.bak` backup on partial or corrupt recovery.
- **Single-Instance & Safe Cleanup**: Automatically releases all force effects and unplugs the virtual controller on disconnect or exit.

---

## Requirements

- **Windows 10 / 11 (64-bit)** with WebView2 Runtime (pre-installed on Windows 11).
- **Logitech G27** driver (Logitech Gaming Software / compatible HID driver).
- **ViGEmBus** driver installed ([ViGEmBus releases](https://github.com/nefarius/ViGEmBus/releases) — note: ViGEmBus is officially archived/retired by its upstream author, though it remains widely used and functional on Windows 10/11).
- **`SDL2.dll`** (64-bit) placed next to `G27Studio.exe` for the SDL DirectInput FFB engine (official binaries from [libsdl.org](https://github.com/libsdl-org/SDL/releases)).

---

## Quick Start with Chiaki-ng

1. Connect your **Logitech G27** and leave the pedals untouched.
2. Launch **`G27Studio.exe`** and verify wheel rotation and pedals in **Panel en vivo**.
3. Click any button on the **DualSense** visual to customize bindings (or import an existing `g27_map.json`).
4. Click **Iniciar puente** (*Start bridge*).
5. Open **Chiaki-ng**, select the virtual Xbox 360 controller, and enable vibration.
6. *(Optional)* Map a wheel button to **Panel táctil** — ensure `T` is bound to Touchpad in Chiaki-ng (default).

---

## Building from Source

Prerequisites: **Node.js 20+**, **Rust (MSVC toolchain)**, and **Visual Studio C++ Build Tools**.

```powershell
# 1. Install frontend dependencies
npm install

# 2. Run Rust unit tests & lints
cd src-tauri
cargo clippy --all-targets -- -D warnings
cargo test

# 3. Build optimized Windows executable (embeds frontend via custom-protocol)
cd ..
npx tauri build --no-bundle
```

The resulting executable is generated at `src-tauri/target/release/g27-studio.exe`. Place `SDL2.dll` (x64) in the same folder when running.

---

## Security & Privacy

- **100 % local**: zero network requests, telemetry, analytics, or external accounts.
- **Strict Content Security Policy (CSP)** enabled in Tauri v2.
- **Safe DLL lookup**: loads `SDL2.dll` only from the executable directory (no CWD hijacking).
- See [SECURITY.md](SECURITY.md) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for details.

---

## License

MIT License — see [LICENSE](LICENSE). Independent open-source project; not affiliated with Logitech, Sony Interactive Entertainment, Microsoft, or Chiaki-ng.

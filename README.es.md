# G27 Studio (Rust) — Puente Logitech G27 para PS5 / Chiaki-ng

[![Windows](https://img.shields.io/badge/OS-Windows%2010%2F11%20x64-0078D6?logo=windows)](https://github.com/aaron09aa/g27-studio-rust)
[![Rust](https://img.shields.io/badge/Motor-Rust%20250%20Hz-DEA584?logo=rust)](https://www.rust-lang.org/)
[![Tauri v2](https://img.shields.io/badge/UI-Tauri%20v2%20%2B%20React-24C8DB?logo=tauri)](https://v2.tauri.app/)
[![License: MIT](https://img.shields.io/badge/Licencia-MIT-4EE0B5.svg)](LICENSE)

> **English:** Read the English documentation in [README.md](README.md).

**G27 Studio (Rust)** es una aplicación nativa para Windows que convierte tu **Logitech G27** (y volantes compatibles como G25 / DFGT) en un **mando virtual Xbox 360 (ViGEmBus)** optimizado para **PS5 / PS4 Remote Play en Chiaki-ng**, con **resorte de centrado permanente + vibración proporcional simultánea**, **panel táctil seguro**, **joystick derecho por botones** y una **interfaz visual fotorrealista**.

---

## Mejoras frente a la versión 1.x (C# WPF + Python portátil)

- **Motor 100 % nativo en Rust (250 Hz)**: elimina la carpeta `runtime/` de Python 3.13 (~30 MB, +40 archivos) y la comunicación JSON Lines entre procesos.
- **Rumble *lock-free***: el callback de vibración de ViGEmBus actualiza valores atómicos sin bloqueos entre hilos.
- **Interfaz visual realista**:
  - Volante estilo **Logitech G27** con giro fluido acelerado por GPU, ángulo en vivo, pedales de acelerador/freno y respuesta visual al rumble.
  - Mando estilo **DualSense Midnight Black** interactivo con botones clicables (etiquetas PlayStation + Xbox), sticks `L3`/`R3` animados, panel táctil e historial gráfico de vibración.
- **Compatibilidad total**: lee y guarda atómicamente en `%LOCALAPPDATA%\G27Studio\settings.json`, conserva perfiles e importa `g27_map.json`.
- **Seguridad reforzada**: CSP estricta en Tauri v2, búsqueda segura de `SDL2.dll` solo junto al ejecutable y validación estricta de entradas.

## Requisitos

- Windows 10 / 11 (64 bits) con WebView2.
- Controlador de Logitech G27 y **ViGEmBus** instalado.
- `SDL2.dll` (64 bits) junto a `G27Studio.exe` para el motor DirectInput FFB.

## Compilación y pruebas

```powershell
npm install
cd src-tauri
cargo clippy --all-targets -- -D warnings
cargo test
cd ..
npx tauri build --no-bundle
```

## Licencia

Licencia MIT — consulta [LICENSE](LICENSE), [SECURITY.md](SECURITY.md) y [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

# G27 Studio (Rust) — Puente Logitech G27 para PS5 / Chiaki-ng

[![Windows](https://img.shields.io/badge/OS-Windows%2010%2F11%20x64-0078D6?logo=windows)](https://github.com/aaron09aa/g27-studio-rust)
[![Rust](https://img.shields.io/badge/Motor-Rust%20250%20Hz-DEA584?logo=rust)](https://www.rust-lang.org/)
[![Tauri v2](https://img.shields.io/badge/UI-Tauri%20v2%20%2B%20React-24C8DB?logo=tauri)](https://v2.tauri.app/)
[![License: MIT](https://img.shields.io/badge/Licencia-MIT-4EE0B5.svg)](LICENSE)

> **English:** Read the English documentation in [README.md](README.md).

**G27 Studio (Rust)** es una aplicación nativa para Windows que convierte tu **Logitech G27** (y volantes compatibles como G25 / DFGT) en un **mando virtual Xbox 360 (ViGEmBus)** optimizado para **PS5 / PS4 Remote Play en Chiaki-ng**, con **resorte de centrado permanente + vibración proporcional simultánea**, **panel táctil seguro**, **joystick derecho por botones** y una **interfaz visual fotorrealista**.

---

## Mejoras frente a la versión 1.x (C# WPF + Python portátil)

- **Motor 100 % nativo en Rust (~250 Hz objetivo)**: elimina la carpeta `runtime/` de Python 3.13 (~30 MB, +40 archivos) y usa temporizador de 1 ms (`timeBeginPeriod(1)`). *(Nota: la latencia final en partida depende también de Chiaki-ng y la red de Remote Play.)*
- **Fuerza con caducidad en SDL2**: traduce las dos señales de vibración del mando virtual junto con un resorte de centrado permanente (no telemetría FFB nativa del juego). En el motor SDL2 los efectos usan duración finita de 1,5 s renovada cada 600 ms para caducar si la app deja de renovarlos (no cubre bloqueos del propio controlador de Windows, el SDK de Logitech ni el autocentrado nativo).
- **Asignación rápida en 1 clic desde el Panel en vivo**: pulsa cualquier botón sobre la foto del DualSense Midnight Black y pulsa el botón físico del G27 al instante.
- **Persistencia resiliente con respaldo**: valida ajustes, mapeos y cada perfil por separado, guardando `settings.json.bak` ante cualquier error para evitar pérdidas.
- **Nota sobre ViGEmBus**: el controlador ViGEmBus está archivado/retirado oficialmente por su autor, aunque sigue siendo funcional en Windows 10/11.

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

# Security Policy

## Scope & Guarantees

G27 Studio (Rust) is designed to run **100 % locally** on Windows:

- **No network access**: The application makes no outbound HTTP/TCP connections and collects no telemetry.
- **Strict Content Security Policy (CSP)**: Enforced in `src-tauri/tauri.conf.json` (`default-src 'self'`).
- **DLL loading safety**: `SDL2.dll` is resolved exclusively relative to the application executable directory (never the current working directory). The optional Logitech SDK is loaded only from its fixed `Program Files` path.
- **Touchpad input scoping**: Synthetic `T` keypresses via `SendInput` are emitted **only** when `chiaki.exe`, `chiaki-ng.exe`, or `chiaki4deck.exe` is the active foreground process.
- **Atomic settings persistence**: Configuration files in `%LOCALAPPDATA%\G27Studio\settings.json` are validated on load and written atomically via temporary file replacement.
- **Export validation**: Diagnostic exports are restricted to `.txt` files with a 5 MB size cap.

## Reporting a Vulnerability

If you discover a security issue, please open a private security advisory on GitHub or contact the maintainer through the repository profile.

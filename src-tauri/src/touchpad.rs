use std::path::Path;
use std::time::{Duration, Instant};

#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND},
    System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION},
    UI::{
        Input::KeyboardAndMouse::{
            SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
        },
        WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    },
};

pub struct TouchpadKey {
    held: bool,
    #[cfg(windows)]
    cached_hwnd: HWND,
    cached_time: Instant,
    cached_allowed: bool,
}

impl TouchpadKey {
    pub fn new() -> Self {
        Self {
            held: false,
            #[cfg(windows)]
            cached_hwnd: std::ptr::null_mut(),
            cached_time: Instant::now() - Duration::from_secs(1),
            cached_allowed: false,
        }
    }

    #[cfg(windows)]
    fn is_chiaki_foreground(&mut self) -> bool {
        let hwnd = unsafe { GetForegroundWindow() };
        let now = Instant::now();
        if hwnd == self.cached_hwnd && now.duration_since(self.cached_time) < Duration::from_millis(100) {
            return self.cached_allowed;
        }
        self.cached_hwnd = hwnd;
        self.cached_time = now;
        self.cached_allowed = false;

        if hwnd.is_null() {
            return false;
        }
        let mut pid: u32 = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid as *mut u32);
        }
        if pid == 0 {
            return false;
        }
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if !handle.is_null() {
            let mut buf = vec![0u16; 1024];
            let mut size = buf.len() as u32;
            let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size) };
            unsafe {
                CloseHandle(handle);
            }
            if ok != 0 {
                let full = String::from_utf16_lossy(&buf[..size as usize]);
                if let Some(name) = Path::new(&full).file_name().and_then(|s| s.to_str()) {
                    let lower = name.to_lowercase();
                    self.cached_allowed = matches!(
                        lower.as_str(),
                        "chiaki.exe" | "chiaki-ng.exe" | "chiaki4deck.exe"
                    );
                }
            }
        }
        self.cached_allowed
    }

    #[cfg(not(windows))]
    fn is_chiaki_foreground(&mut self) -> bool {
        false
    }

    #[cfg(windows)]
    fn send_key(down: bool) -> Result<(), String> {
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: b'T' as u16,
                    wScan: 0,
                    dwFlags: if down { 0 } else { KEYEVENTF_KEYUP },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let sent = unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) };
        if sent != 1 {
            return Err(
                "No se pudo enviar el panel táctil. Ejecuta Chiaki y G27 Studio con el mismo nivel de permisos."
                    .into(),
            );
        }
        Ok(())
    }

    #[cfg(not(windows))]
    fn send_key(_down: bool) -> Result<(), String> {
        Ok(())
    }

    pub fn update(&mut self, pressed: bool) -> Result<(), String> {
        let down = pressed && self.is_chiaki_foreground();
        if down != self.held {
            Self::send_key(down)?;
            self.held = down;
        }
        Ok(())
    }
}

impl Default for TouchpadKey {
    fn default() -> Self {
        Self::new()
    }
}

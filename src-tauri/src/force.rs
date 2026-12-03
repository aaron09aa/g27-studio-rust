use crate::config::{effective_raw, scaled_level, Settings};
use libloading::Library;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[cfg(windows)]
use windows_sys::Win32::Foundation::HWND;
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetDesktopWindow, WS_POPUP,
};

pub trait ForceEngine: Send {
    fn name(&self) -> &'static str;
    fn ready(&self) -> bool;
    fn spring_on(&self) -> bool;
    fn note(&self) -> &str;
    fn set_rumble(&mut self, rumble: (u8, u8));
    fn update_live(&mut self, vibration: i32, threshold: i32, mode: String);
    fn stop_effects(&mut self);
    fn tick(&mut self) -> Result<(), String>;
    fn stop(&mut self);
}

// ============================================================================
// SDL2 Haptic (DirectInput FFB)
// ============================================================================

#[repr(C)]
#[derive(Clone, Copy)]
struct HapticDirection {
    kind: u8,
    dir: [i32; 3],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct HapticConstant {
    kind: u16,
    direction: HapticDirection,
    length: u32,
    delay: u16,
    button: u16,
    interval: u16,
    level: i16,
    attack_length: u16,
    attack_level: u16,
    fade_length: u16,
    fade_level: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct HapticPeriodic {
    kind: u16,
    direction: HapticDirection,
    length: u32,
    delay: u16,
    button: u16,
    interval: u16,
    period: u16,
    magnitude: i16,
    offset: i16,
    phase: u16,
    attack_length: u16,
    attack_level: u16,
    fade_length: u16,
    fade_level: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct HapticCondition {
    kind: u16,
    direction: HapticDirection,
    length: u32,
    delay: u16,
    button: u16,
    interval: u16,
    right_sat: [u16; 3],
    left_sat: [u16; 3],
    right_coeff: [i16; 3],
    left_coeff: [i16; 3],
    deadband: [u16; 3],
    center: [i16; 3],
}

#[repr(C)]
#[derive(Clone, Copy)]
union HapticEffect {
    kind: u16,
    constant: HapticConstant,
    periodic: HapticPeriodic,
    condition: HapticCondition,
    pad: [u8; 160],
}

const SDL_HAPTIC_CONSTANT: u16 = 1;
const SDL_HAPTIC_SINE: u16 = 2;
const SDL_HAPTIC_SPRING: u16 = 1 << 7;
/// Duración finita (watchdog) para todos los efectos SDL: si el proceso se bloquea
/// o muere abruptamente, el volante se libera solo en <= 1,5 s.
const SDL_EFFECT_TTL_MS: u32 = 1500;
const SDL_REFRESH_INTERVAL: Duration = Duration::from_millis(600);
const SDL_INIT_JOYSTICK_HAPTIC: u32 = 0x200 | 0x1000;

struct SdlFns {
    init: unsafe extern "C" fn(u32) -> c_int,
    quit_subsystem: unsafe extern "C" fn(u32),
    get_error: unsafe extern "C" fn() -> *const c_char,
    num_joysticks: unsafe extern "C" fn() -> c_int,
    joystick_name_for_index: unsafe extern "C" fn(c_int) -> *const c_char,
    joystick_open: unsafe extern "C" fn(c_int) -> *mut c_void,
    joystick_close: unsafe extern "C" fn(*mut c_void),
    joystick_update: unsafe extern "C" fn(),
    joystick_get_attached: unsafe extern "C" fn(*mut c_void) -> c_int,
    haptic_open_from_joystick: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    haptic_close: unsafe extern "C" fn(*mut c_void),
    haptic_query: unsafe extern "C" fn(*mut c_void) -> u32,
    haptic_set_gain: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
    haptic_set_autocenter: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
    haptic_new_effect: unsafe extern "C" fn(*mut c_void, *mut HapticEffect) -> c_int,
    haptic_run_effect: unsafe extern "C" fn(*mut c_void, c_int, u32) -> c_int,
    haptic_update_effect: unsafe extern "C" fn(*mut c_void, c_int, *mut HapticEffect) -> c_int,
    haptic_stop_all: unsafe extern "C" fn(*mut c_void) -> c_int,
}

pub struct SdlHapticEngine {
    _lib: Option<Library>,
    fns: Option<SdlFns>,
    initialized: bool,
    joy: *mut c_void,
    haptic: *mut c_void,
    const_id: c_int,
    sine_id: c_int,
    spring_id: c_int,
    const_eff: HapticEffect,
    sine_eff: HapticEffect,
    last_refresh: Instant,
    strength: i32,
    vibration: i32,
    threshold: i32,
    mode: String,
    autocenter: bool,
    rumble: (u8, u8),
    applied: (u8, u8),
    sign: i32,
    next_flip: Instant,
    shaking: bool,
    ready: bool,
    on: bool,
    note: String,
}

unsafe impl Send for SdlHapticEngine {}

fn find_sdl_dll() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("SDL2.dll"));
            candidates.push(dir.join("deps").join("SDL2.dll"));
            #[cfg(debug_assertions)]
            if let Some(parent) = dir.parent().and_then(|p| p.parent()) {
                candidates.push(parent.join("SDL2.dll"));
            }
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

impl SdlHapticEngine {
    pub fn start_new(settings: &Settings) -> Self {
        let strength = if settings.centering == "spring" {
            settings.force
        } else {
            0
        };
        let mut engine = Self {
            _lib: None,
            fns: None,
            initialized: false,
            joy: std::ptr::null_mut(),
            haptic: std::ptr::null_mut(),
            const_id: -1,
            sine_id: -1,
            spring_id: -1,
            const_eff: HapticEffect { pad: [0; 160] },
            sine_eff: HapticEffect { pad: [0; 160] },
            last_refresh: Instant::now(),
            strength,
            vibration: settings.vibration,
            threshold: settings.vibration_min,
            mode: settings.vibration_mode.clone(),
            autocenter: settings.centering == "native",
            rumble: (0, 0),
            applied: (0, 0),
            sign: 1,
            next_flip: Instant::now(),
            shaking: false,
            ready: false,
            on: false,
            note: String::new(),
        };
        engine.init();
        engine
    }

    fn err(&self) -> String {
        if let Some(fns) = &self.fns {
            let ptr = unsafe { (fns.get_error)() };
            if !ptr.is_null() {
                return unsafe { CStr::from_ptr(ptr) }
                    .to_string_lossy()
                    .into_owned();
            }
        }
        String::new()
    }

    fn direction(kind: u8) -> HapticDirection {
        HapticDirection {
            kind,
            dir: [if kind == 1 { 1 } else { 0 }, 0, 0],
        }
    }

    fn new_effect<F: Fn(HapticDirection) -> HapticEffect>(
        &self,
        make: F,
    ) -> (c_int, HapticEffect) {
        let Some(fns) = self.fns.as_ref() else {
            return (-1, HapticEffect { pad: [0; 160] });
        };
        for kind in [3u8, 1u8] {
            let mut eff = make(Self::direction(kind));
            let id = unsafe { (fns.haptic_new_effect)(self.haptic, &mut eff) };
            if id >= 0 {
                return (id, eff);
            }
        }
        (-1, HapticEffect { pad: [0; 160] })
    }

    fn init(&mut self) {
        for hint in [
            "SDL_JOYSTICK_HIDAPI",
            "SDL_JOYSTICK_RAWINPUT",
            "SDL_JOYSTICK_WGI",
        ] {
            if std::env::var_os(hint).is_none() {
                std::env::set_var(hint, "0");
            }
        }

        let Some(dll) = find_sdl_dll() else {
            self.note = "No se encontró SDL2.dll junto al ejecutable.".into();
            return;
        };

        let lib = match unsafe { Library::new(&dll) } {
            Ok(l) => l,
            Err(e) => {
                self.note = format!("No se pudo cargar SDL2.dll: {e}");
                return;
            }
        };

        let fns = unsafe {
            let load = || -> Result<SdlFns, libloading::Error> {
                Ok(SdlFns {
                    init: *lib.get(b"SDL_Init\0")?,
                    quit_subsystem: *lib.get(b"SDL_QuitSubSystem\0")?,
                    get_error: *lib.get(b"SDL_GetError\0")?,
                    num_joysticks: *lib.get(b"SDL_NumJoysticks\0")?,
                    joystick_name_for_index: *lib.get(b"SDL_JoystickNameForIndex\0")?,
                    joystick_open: *lib.get(b"SDL_JoystickOpen\0")?,
                    joystick_close: *lib.get(b"SDL_JoystickClose\0")?,
                    joystick_update: *lib.get(b"SDL_JoystickUpdate\0")?,
                    joystick_get_attached: *lib.get(b"SDL_JoystickGetAttached\0")?,
                    haptic_open_from_joystick: *lib.get(b"SDL_HapticOpenFromJoystick\0")?,
                    haptic_close: *lib.get(b"SDL_HapticClose\0")?,
                    haptic_query: *lib.get(b"SDL_HapticQuery\0")?,
                    haptic_set_gain: *lib.get(b"SDL_HapticSetGain\0")?,
                    haptic_set_autocenter: *lib.get(b"SDL_HapticSetAutocenter\0")?,
                    haptic_new_effect: *lib.get(b"SDL_HapticNewEffect\0")?,
                    haptic_run_effect: *lib.get(b"SDL_HapticRunEffect\0")?,
                    haptic_update_effect: *lib.get(b"SDL_HapticUpdateEffect\0")?,
                    haptic_stop_all: *lib.get(b"SDL_HapticStopAll\0")?,
                })
            };
            match load() {
                Ok(f) => f,
                Err(e) => {
                    self.note = format!("SDL2.dll incompleta: {e}");
                    return;
                }
            }
        };

        self._lib = Some(lib);
        self.fns = Some(fns);

        let fns = self.fns.as_ref().unwrap();
        if unsafe { (fns.init)(SDL_INIT_JOYSTICK_HAPTIC) } != 0 {
            self.note = format!("SDL no inició: {}", self.err());
            return;
        }
        self.initialized = true;

        let count = unsafe { (fns.num_joysticks)() };
        let mut names = Vec::new();
        for i in 0..count {
            let ptr = unsafe { (fns.joystick_name_for_index)(i) };
            let name = if ptr.is_null() {
                String::new()
            } else {
                unsafe { CStr::from_ptr(ptr) }
                    .to_string_lossy()
                    .into_owned()
            };
            names.push((i, name));
        }

        let pick = names
            .iter()
            .find(|(_, n)| n.to_lowercase().contains("g27"))
            .or_else(|| {
                names.iter().find(|(_, n)| {
                    let l = n.to_lowercase();
                    l.contains("logitech") || l.contains("racing wheel")
                })
            })
            .map(|(i, _)| *i);

        let Some(idx) = pick else {
            let list: Vec<String> = names.into_iter().map(|(_, n)| n).collect();
            self.note = format!(
                "SDL no ve el G27. Dispositivos: {}",
                if list.is_empty() {
                    "ninguno".into()
                } else {
                    list.join(", ")
                }
            );
            return;
        };

        self.joy = unsafe { (fns.joystick_open)(idx) };
        if self.joy.is_null() {
            self.note = format!("SDL no abrió el volante: {}", self.err());
            return;
        }

        self.haptic = unsafe { (fns.haptic_open_from_joystick)(self.joy) };
        if self.haptic.is_null() {
            self.note = format!("SDL no abrió la fuerza del volante: {}", self.err());
            return;
        }

        unsafe {
            (fns.haptic_set_gain)(self.haptic, 100);
        }
        let ac = if self.autocenter { 100 } else { 0 };
        if unsafe { (fns.haptic_set_autocenter)(self.haptic, ac) } < 0 {
            self.note = format!("El controlador rechazó el autocentrado: {}", self.err());
            if self.autocenter {
                return;
            }
        }
        let caps = unsafe { (fns.haptic_query)(self.haptic) };

        let (cid, ceff) = self.new_effect(|direction| HapticEffect {
            constant: HapticConstant {
                kind: SDL_HAPTIC_CONSTANT,
                direction,
                length: SDL_EFFECT_TTL_MS,
                delay: 0,
                button: 0,
                interval: 0,
                level: 0,
                attack_length: 0,
                attack_level: 0,
                fade_length: 0,
                fade_level: 0,
            },
        });
        let (sid, seff) = self.new_effect(|direction| HapticEffect {
            periodic: HapticPeriodic {
                kind: SDL_HAPTIC_SINE,
                direction,
                length: SDL_EFFECT_TTL_MS,
                delay: 0,
                button: 0,
                interval: 0,
                period: 30,
                magnitude: 0,
                offset: 0,
                phase: 0,
                attack_length: 0,
                attack_level: 0,
                fade_length: 0,
                fade_level: 0,
            },
        });

        self.const_id = cid;
        self.const_eff = ceff;
        self.sine_id = sid;
        self.sine_eff = seff;

        if cid < 0 && sid < 0 {
            self.note = format!(
                "El G27 rechazó los efectos (capacidades {caps:#x}): {}",
                self.err()
            );
            return;
        }

        let Some(fns) = self.fns.as_ref() else {
            return;
        };
        for id in [cid, sid] {
            if id >= 0 && unsafe { (fns.haptic_run_effect)(self.haptic, id, 1) } < 0 {
                self.note = format!("SDL no pudo iniciar el efecto: {}", self.err());
                return;
            }
        }

        if !matches!(self.mode.as_str(), "scaled" | "max" | "shake") && sid < 0 {
            self.note = "Este dispositivo no admite el efecto periódico seleccionado.".into();
            return;
        }

        self.ready = true;
        self.last_refresh = Instant::now();
        if self.strength > 0 {
            let coeff = ((self.strength as f64 / 20.0) * 32767.0).min(32767.0) as i16;
            let (sp_id, _) = self.new_effect(|direction| HapticEffect {
                condition: HapticCondition {
                    kind: SDL_HAPTIC_SPRING,
                    direction,
                    length: SDL_EFFECT_TTL_MS,
                    delay: 0,
                    button: 0,
                    interval: 0,
                    right_sat: [32767; 3],
                    left_sat: [32767; 3],
                    right_coeff: [coeff; 3],
                    left_coeff: [coeff; 3],
                    deadband: [0; 3],
                    center: [0; 3],
                },
            });
            self.spring_id = sp_id;
            let Some(fns) = self.fns.as_ref() else {
                return;
            };
            if sp_id >= 0 {
                self.on = unsafe { (fns.haptic_run_effect)(self.haptic, sp_id, 1) } == 0;
            }
            if !self.on {
                self.note = "SDL no pudo activar el resorte.".into();
                self.ready = false;
            } else {
                self.note.clear();
            }
        }
    }

    fn set_const(&mut self, percent: i32) -> Result<(), String> {
        if self.const_id < 0 {
            return Ok(());
        }
        let Some(fns) = self.fns.as_ref() else {
            return Err("SDL2 no inicializado".into());
        };
        let level = ((percent.clamp(-100, 100) as f64) / 100.0 * 32767.0) as i16;
        unsafe {
            self.const_eff.constant.level = level;
            if (fns.haptic_update_effect)(self.haptic, self.const_id, &mut self.const_eff) < 0 {
                return Err(format!("Se perdió el efecto de fuerza: {}", self.err()));
            }
        }
        Ok(())
    }

    fn set_sine(&mut self, percent: i32, period: u16) -> Result<(), String> {
        if self.sine_id < 0 {
            return Ok(());
        }
        let Some(fns) = self.fns.as_ref() else {
            return Err("SDL2 no inicializado".into());
        };
        let mag = ((percent.clamp(0, 100) as f64) / 100.0 * 32767.0) as i16;
        unsafe {
            self.sine_eff.periodic.magnitude = mag;
            self.sine_eff.periodic.period = period;
            if (fns.haptic_update_effect)(self.haptic, self.sine_id, &mut self.sine_eff) < 0 {
                return Err(format!("Se perdió el efecto de vibración: {}", self.err()));
            }
        }
        Ok(())
    }
}

impl ForceEngine for SdlHapticEngine {
    fn name(&self) -> &'static str {
        "sdl"
    }
    fn ready(&self) -> bool {
        self.ready
    }
    fn spring_on(&self) -> bool {
        self.on
    }
    fn note(&self) -> &str {
        &self.note
    }
    fn set_rumble(&mut self, rumble: (u8, u8)) {
        self.rumble = rumble;
    }
    fn update_live(&mut self, vibration: i32, threshold: i32, mode: String) {
        self.stop_effects();
        self.vibration = vibration;
        self.threshold = threshold;
        self.mode = mode;
        self.applied = (0, 0);
    }
    fn stop_effects(&mut self) {
        if self.ready {
            let _ = self.set_const(0);
            let _ = self.set_sine(0, 30);
        }
        self.shaking = false;
        self.applied = (0, 0);
    }
    fn tick(&mut self) -> Result<(), String> {
        if let Some(fns) = &self.fns {
            if !self.joy.is_null() {
                unsafe {
                    (fns.joystick_update)();
                    if (fns.joystick_get_attached)(self.joy) == 0 {
                        self.ready = false;
                        return Ok(());
                    }
                }
            }
        }
        if !self.ready {
            return Ok(());
        }

        // Renovar watchdog de efectos finitos cada 600 ms y comprobar resultado
        let now = Instant::now();
        if now.duration_since(self.last_refresh) >= SDL_REFRESH_INTERVAL {
            self.last_refresh = now;
            if let Some(fns) = &self.fns {
                if self.on
                    && self.spring_id >= 0
                    && unsafe { (fns.haptic_run_effect)(self.haptic, self.spring_id, 1) } < 0
                {
                    self.on = false;
                    self.ready = false;
                    self.note = format!("Falló la renovación del resorte SDL: {}", self.err());
                    return Ok(());
                }
                if self.shaking
                    && self.const_id >= 0
                    && unsafe { (fns.haptic_run_effect)(self.haptic, self.const_id, 1) } < 0
                {
                    self.ready = false;
                    self.on = false;
                    self.note = format!("Falló la renovación de fuerza SDL: {}", self.err());
                    return Ok(());
                }
                if self.applied != (0, 0)
                    && self.sine_id >= 0
                    && unsafe { (fns.haptic_run_effect)(self.haptic, self.sine_id, 1) } < 0
                {
                    self.ready = false;
                    self.on = false;
                    self.note = format!("Falló la renovación de vibración SDL: {}", self.err());
                    return Ok(());
                }
            }
        }

        if self.vibration <= 0 {
            return Ok(());
        }
        let (large, small) = self.rumble;
        let raw = effective_raw(self.rumble, self.threshold);
        if raw <= 0.0 {
            if self.shaking || self.applied != (0, 0) {
                self.stop_effects();
            }
            return Ok(());
        }
        let level = match self.mode.as_str() {
            "max" => self.vibration,
            "scaled" => scaled_level(raw, self.vibration),
            _ => (raw.sqrt().max(0.4) * self.vibration as f64).min(100.0) as i32,
        };
        if matches!(self.mode.as_str(), "shake" | "max" | "scaled") {
            let was_shaking = self.shaking;
            if !was_shaking || now >= self.next_flip {
                self.sign = -self.sign;
                let half_ms = if large >= small { 60 } else { 35 };
                self.next_flip = now + Duration::from_millis(half_ms);
                self.shaking = true;
                let scale = if self.mode == "shake" { 0.6 } else { 1.0 };
                let pct = (self.sign as f64 * level as f64 * scale) as i32;
                self.set_const(pct)?;
                if !was_shaking && self.const_id >= 0 {
                    if let Some(fns) = &self.fns {
                        if unsafe { (fns.haptic_run_effect)(self.haptic, self.const_id, 1) } < 0 {
                            self.ready = false;
                            self.on = false;
                            self.note = format!("No se pudo reactivar fuerza SDL: {}", self.err());
                            return Ok(());
                        }
                    }
                }
            }
        }
        if self.mode != "shake" && self.rumble != self.applied {
            let was_idle = self.applied == (0, 0);
            self.applied = self.rumble;
            let period = if large >= small { 40 } else { 16 };
            self.set_sine(level, period)?;
            if was_idle && self.sine_id >= 0 {
                if let Some(fns) = &self.fns {
                    if unsafe { (fns.haptic_run_effect)(self.haptic, self.sine_id, 1) } < 0 {
                        self.ready = false;
                        self.on = false;
                        self.note = format!("No se pudo reactivar vibración SDL: {}", self.err());
                        return Ok(());
                    }
                }
            }
        }
        Ok(())
    }

    fn stop(&mut self) {
        if let Some(fns) = &self.fns {
            unsafe {
                if !self.haptic.is_null() {
                    (fns.haptic_stop_all)(self.haptic);
                    (fns.haptic_close)(self.haptic);
                }
                if !self.joy.is_null() {
                    (fns.joystick_close)(self.joy);
                }
                if self.initialized {
                    (fns.quit_subsystem)(SDL_INIT_JOYSTICK_HAPTIC);
                }
            }
        }
        self.haptic = std::ptr::null_mut();
        self.joy = std::ptr::null_mut();
        self.initialized = false;
        self.ready = false;
        self.on = false;
    }
}

impl Drop for SdlHapticEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

// ============================================================================
// Logitech Gaming Software SDK Engine (fallback / opcional)
// ============================================================================

struct LogiFns {
    init_with_window: unsafe extern "C" fn(bool, *mut c_void) -> bool,
    shutdown: unsafe extern "C" fn(),
    update: unsafe extern "C" fn() -> bool,
    is_model_connected: unsafe extern "C" fn(c_int, c_int) -> bool,
    has_ffb: unsafe extern "C" fn(c_int) -> bool,
    play_spring: unsafe extern "C" fn(c_int, c_int, c_int, c_int) -> bool,
    stop_spring: unsafe extern "C" fn(c_int) -> bool,
    play_constant: Option<unsafe extern "C" fn(c_int, c_int) -> bool>,
    stop_constant: Option<unsafe extern "C" fn(c_int) -> bool>,
    play_surface: Option<unsafe extern "C" fn(c_int, c_int, c_int, c_int) -> bool>,
    stop_surface: Option<unsafe extern "C" fn(c_int) -> bool>,
    play_dirt: Option<unsafe extern "C" fn(c_int, c_int) -> bool>,
    stop_dirt: Option<unsafe extern "C" fn(c_int) -> bool>,
    play_bumpy: Option<unsafe extern "C" fn(c_int, c_int) -> bool>,
    stop_bumpy: Option<unsafe extern "C" fn(c_int) -> bool>,
}

pub struct LogitechSdkEngine {
    _lib: Option<Library>,
    fns: Option<LogiFns>,
    #[cfg(windows)]
    window: HWND,
    index: c_int,
    strength: i32,
    vibration: i32,
    threshold: i32,
    mode: String,
    rumble: (u8, u8),
    applied: (u8, u8),
    sign: i32,
    next_flip: Instant,
    shaking: bool,
    ready: bool,
    on: bool,
    note: String,
}

unsafe impl Send for LogitechSdkEngine {}

impl LogitechSdkEngine {
    pub fn start_new(settings: &Settings) -> Self {
        let strength = if settings.centering == "spring" {
            settings.force
        } else {
            0
        };
        let mut engine = Self {
            _lib: None,
            fns: None,
            #[cfg(windows)]
            window: std::ptr::null_mut(),
            index: -1,
            strength,
            vibration: settings.vibration,
            threshold: settings.vibration_min,
            mode: settings.vibration_mode.clone(),
            rumble: (0, 0),
            applied: (0, 0),
            sign: 1,
            next_flip: Instant::now(),
            shaking: false,
            ready: false,
            on: false,
            note: String::new(),
        };
        engine.init();
        engine
    }

    #[cfg(windows)]
    fn init(&mut self) {
        let candidates = [
            Path::new(r"C:\Program Files\Logitech\Gaming Software\SDKs\LogiSteeringWheel.dll"),
            Path::new(r"C:\Program Files\Logitech\Gaming Software\SDKs\LogitechSteeringWheel.dll"),
        ];
        let Some(dll) = candidates.into_iter().find(|p| p.is_file()) else {
            self.note = "No encontré el SDK de Logitech (Logitech Gaming Software).".into();
            return;
        };
        let lib = match unsafe { Library::new(dll) } {
            Ok(l) => l,
            Err(e) => {
                self.note = format!("No se pudo cargar SDK Logitech: {e}");
                return;
            }
        };
        let fns = unsafe {
            let load = || -> Result<LogiFns, libloading::Error> {
                Ok(LogiFns {
                    init_with_window: *lib.get(b"LogiSteeringInitializeWithWindow\0")?,
                    shutdown: *lib.get(b"LogiSteeringShutdown\0")?,
                    update: *lib.get(b"LogiUpdate\0")?,
                    is_model_connected: *lib.get(b"LogiIsModelConnected\0")?,
                    has_ffb: *lib.get(b"LogiHasForceFeedback\0")?,
                    play_spring: *lib.get(b"LogiPlaySpringForce\0")?,
                    stop_spring: *lib.get(b"LogiStopSpringForce\0")?,
                    play_constant: lib.get(b"LogiPlayConstantForce\0").ok().map(|f| *f),
                    stop_constant: lib.get(b"LogiStopConstantForce\0").ok().map(|f| *f),
                    play_surface: lib.get(b"LogiPlaySurfaceEffect\0").ok().map(|f| *f),
                    stop_surface: lib.get(b"LogiStopSurfaceEffect\0").ok().map(|f| *f),
                    play_dirt: lib.get(b"LogiPlayDirtRoadEffect\0").ok().map(|f| *f),
                    stop_dirt: lib.get(b"LogiStopDirtRoadEffect\0").ok().map(|f| *f),
                    play_bumpy: lib.get(b"LogiPlayBumpyRoadEffect\0").ok().map(|f| *f),
                    stop_bumpy: lib.get(b"LogiStopBumpyRoadEffect\0").ok().map(|f| *f),
                })
            };
            match load() {
                Ok(f) => f,
                Err(e) => {
                    self.note = format!("SDK Logitech incompleto: {e}");
                    return;
                }
            }
        };

        let class_name: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let win_name: Vec<u16> = "G27\0".encode_utf16().collect();
        let own = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                win_name.as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        self.window = own;
        let desktop = unsafe { GetDesktopWindow() };

        let mut found_idx = None;
        for hwnd in [own, desktop] {
            if hwnd.is_null() {
                continue;
            }
            if !unsafe { (fns.init_with_window)(false, hwnd) } {
                continue;
            }
            for _ in 0..10 {
                unsafe { (fns.update)() };
                std::thread::sleep(Duration::from_millis(50));
            }
            for i in 0..4 {
                if unsafe { (fns.is_model_connected)(i, 0) } {
                    found_idx = Some(i);
                    break;
                }
            }
            if found_idx.is_some() {
                break;
            }
            unsafe { (fns.shutdown)() };
        }

        let Some(idx) = found_idx else {
            self.note = "El SDK de Logitech no encontró el G27.".into();
            return;
        };
        if !unsafe { (fns.has_ffb)(idx) } {
            unsafe { (fns.shutdown)() };
            self.note = "El SDK dice que el G27 no tiene force feedback disponible.".into();
            return;
        }

        self.index = idx;
        self.ready = true;
        if self.strength > 0 {
            self.on = unsafe { (fns.play_spring)(idx, 0, self.strength * 5, 100) };
            if !self.on {
                self.note = "No se pudo activar el resorte.".into();
                self.ready = false;
            }
        }
        self._lib = Some(lib);
        self.fns = Some(fns);
    }

    #[cfg(not(windows))]
    fn init(&mut self) {
        self.note = "SDK de Logitech solo disponible en Windows.".into();
    }

    fn apply_shake(&mut self) {
        let Some(fns) = &self.fns else { return };
        let (large, small) = self.rumble;
        let raw = effective_raw(self.rumble, self.threshold);
        if raw <= 0.0 {
            if self.shaking {
                if let Some(stop_c) = fns.stop_constant {
                    unsafe { stop_c(self.index) };
                }
                self.shaking = false;
            }
            return;
        }
        let now = Instant::now();
        if self.shaking && now < self.next_flip {
            return;
        }
        let half_ms = if large >= small { 60 } else { 35 };
        let magnitude = if self.mode == "scaled" {
            scaled_level(raw, self.vibration)
        } else {
            let scale = if self.mode == "max" { 1.0 } else { 0.6 };
            ((raw.sqrt().max(0.4) * self.vibration as f64).min(100.0) * scale) as i32
        };
        self.sign = -self.sign;
        self.next_flip = now + Duration::from_millis(half_ms);
        self.shaking = true;
        if let Some(play_c) = fns.play_constant {
            unsafe { play_c(self.index, self.sign * magnitude) };
        }
    }
}

impl ForceEngine for LogitechSdkEngine {
    fn name(&self) -> &'static str {
        "logitech"
    }
    fn ready(&self) -> bool {
        self.ready
    }
    fn spring_on(&self) -> bool {
        self.on
    }
    fn note(&self) -> &str {
        &self.note
    }
    fn set_rumble(&mut self, rumble: (u8, u8)) {
        self.rumble = rumble;
    }
    fn update_live(&mut self, vibration: i32, threshold: i32, mode: String) {
        self.stop_effects();
        self.vibration = vibration;
        self.threshold = threshold;
        self.mode = mode;
        self.applied = (0, 0);
    }
    fn stop_effects(&mut self) {
        if let Some(fns) = &self.fns {
            unsafe {
                if let Some(f) = fns.stop_surface {
                    f(self.index);
                }
                if let Some(f) = fns.stop_constant {
                    f(self.index);
                }
                if let Some(f) = fns.stop_dirt {
                    f(self.index);
                }
                if let Some(f) = fns.stop_bumpy {
                    f(self.index);
                }
            }
        }
        self.shaking = false;
    }
    fn tick(&mut self) -> Result<(), String> {
        let Some(fns) = &self.fns else { return Ok(()) };
        unsafe {
            (fns.update)();
            if !(fns.is_model_connected)(self.index, 0) {
                self.ready = false;
                return Ok(());
            }
        }
        if !self.ready || self.vibration <= 0 {
            return Ok(());
        }
        if matches!(self.mode.as_str(), "shake" | "max" | "scaled") {
            self.apply_shake();
        }
        if self.mode == "shake" || self.rumble == self.applied {
            return Ok(());
        }
        self.applied = self.rumble;
        let (large, small) = self.rumble;
        let raw = effective_raw(self.rumble, self.threshold);
        let level = if raw <= 0.0 {
            0
        } else if self.mode == "max" {
            self.vibration
        } else if self.mode == "scaled" {
            scaled_level(raw, self.vibration)
        } else {
            (raw.sqrt() * self.vibration as f64)
                .max(0.3 * self.vibration as f64)
                .min(self.vibration as f64) as i32
        };
        if level < 1 {
            self.stop_effects();
            return Ok(());
        }
        let Some(fns) = &self.fns else { return Ok(()) };
        let period = if large >= small { 40 } else { 16 };
        unsafe {
            match self.mode.as_str() {
                "max" | "scaled" => {
                    if let Some(f) = fns.play_surface {
                        f(self.index, 1, level, period);
                    }
                    if let Some(f) = fns.play_dirt {
                        f(self.index, level);
                    }
                }
                "buzz" | "square" => {
                    let kind = if self.mode == "buzz" { 0 } else { 1 };
                    if let Some(f) = fns.play_surface {
                        f(self.index, kind, level, period);
                    }
                }
                "dirt" => {
                    if let Some(f) = fns.play_dirt {
                        f(self.index, level);
                    }
                }
                "bumpy" => {
                    if let Some(f) = fns.play_bumpy {
                        f(self.index, level);
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn stop(&mut self) {
        if self.ready && self.vibration > 0 {
            self.stop_effects();
        }
        if let Some(fns) = &self.fns {
            if self.on {
                unsafe { (fns.stop_spring)(self.index) };
            }
            unsafe { (fns.shutdown)() };
        }
        self.fns = None;
        #[cfg(windows)]
        if !self.window.is_null() {
            unsafe { DestroyWindow(self.window) };
            self.window = std::ptr::null_mut();
        }
        self.ready = false;
        self.on = false;
    }
}

impl Drop for LogitechSdkEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

// ============================================================================
// Factory
// ============================================================================

pub fn start_engine(settings: &Settings) -> (Option<Box<dyn ForceEngine>>, String) {
    let order: &[&str] = match settings.engine.as_str() {
        "sdl" => &["sdl"],
        "logitech" => &["logitech"],
        _ => &["sdl", "logitech"],
    };
    let mut notes = Vec::new();
    for name in order {
        let mut eng: Box<dyn ForceEngine> = if *name == "sdl" {
            Box::new(SdlHapticEngine::start_new(settings))
        } else {
            Box::new(LogitechSdkEngine::start_new(settings))
        };
        if eng.ready() {
            let note = eng.note().to_string();
            return (Some(eng), note);
        }
        notes.push(format!("{name}: {}", eng.note()));
        eng.stop();
    }
    (None, notes.join(" | "))
}

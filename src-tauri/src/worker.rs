use crate::config::{
    mapped_buttons, pedal_trigger, pick_device, pressed_numbers, right_stick, steering, stick_y,
    AxesConfig, DeviceInfo, Mapping, Profile, RawState, Settings, Store, AXES, TARGETS,
};
use crate::force::{start_engine, ForceEngine};
use crate::gamepad::VirtualGamepad;
use crate::leds::{compute_led_mask, G27Leds};
use crate::touchpad::TouchpadKey;
use crate::winmm::WinmmReader;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigPayload {
    pub settings: Settings,
    pub mapping: Mapping,
    pub profiles: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReportPayload {
    pub wheel: i16,
    pub gas: u8,
    pub brake: u8,
    pub left_y: i16,
    pub right_x: i16,
    pub right_y: i16,
    pub targets: Vec<String>,
    pub buttons: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusPayload {
    pub connected: bool,
    pub running: bool,
    pub device: Option<DeviceInfo>,
    pub devices: Vec<DeviceInfo>,
    pub report: ReportPayload,
    pub raw: Option<RawState>,
    pub rumble: (u8, u8),
    pub events: u64,
    pub force: bool,
    pub spring: bool,
    pub engine: String,
    pub capture: bool,
    pub capture_target: Option<String>,
    pub testing: bool,
    pub led_mask: u8,
    pub hz: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WorkerEvent {
    Config(ConfigPayload),
    Status(StatusPayload),
    Log { message: String },
    Error { message: String },
}

pub enum WorkerCommand {
    RequestConfig,
    Start,
    Stop,
    UpdateSettings(Settings),
    Defaults,
    ResetMapping,
    MapButton { button: u32, target: Option<String> },
    CaptureButton { target: String },
    CancelCapture,
    SetAxes(AxesConfig),
    LearnAxis { role: String },
    Calibrate,
    TestVibration { level: u8 },
    SaveProfile { name: String },
    LoadProfile { name: String },
    DeleteProfile { name: String },
    ImportMap { path: PathBuf },
    Quit,
}

struct ButtonCapture {
    target: String,
    deadline: Instant,
    previous_mask: u32,
}

struct AxisCapture {
    role: String,
    deadline: Instant,
    lo: BTreeMap<&'static str, u32>,
    hi: BTreeMap<&'static str, u32>,
}

pub struct WorkerHandle {
    pub tx: Sender<WorkerCommand>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl WorkerHandle {
    pub fn spawn<F>(data_dir: PathBuf, emit: F) -> Self
    where
        F: Fn(WorkerEvent) + Send + 'static,
    {
        let (tx, rx) = mpsc::channel::<WorkerCommand>();
        let join = std::thread::Builder::new()
            .name("g27-bridge-worker".into())
            .spawn(move || run_worker(data_dir, rx, emit))
            .expect("No se pudo iniciar el hilo del motor G27");
        Self {
            tx,
            join: Some(join),
        }
    }

    pub fn send(&self, cmd: WorkerCommand) -> Result<(), String> {
        self.tx
            .send(cmd)
            .map_err(|_| "El motor nativo no está disponible.".to_string())
    }

    pub fn shutdown(&mut self) {
        let _ = self.tx.send(WorkerCommand::Quit);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for WorkerHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct WorkerState<F: Fn(WorkerEvent)> {
    store: Store,
    emit: F,
    winmm: WinmmReader,
    devices: Vec<DeviceInfo>,
    dev: Option<DeviceInfo>,
    pad: Option<VirtualGamepad>,
    engine: Option<Box<dyn ForceEngine>>,
    touchpad: Option<TouchpadKey>,
    leds: G27Leds,
    last_led_mask: u8,
    running: bool,
    rumble: (u8, u8),
    events: u64,
    rest: Option<(u32, u32)>,
    raw: Option<RawState>,
    capture: Option<ButtonCapture>,
    axis_capture: Option<AxisCapture>,
    test_until: Option<Instant>,
    test_level: u8,
    retry_at: Instant,
    last_scan: Instant,
    last_status: Instant,
    ticks_in_sec: u32,
    last_hz_time: Instant,
    measured_hz: u32,
}

impl<F: Fn(WorkerEvent)> WorkerState<F> {
    fn new(data_dir: &Path, emit: F) -> Self {
        let now = Instant::now();
        Self {
            store: Store::load(data_dir),
            emit,
            winmm: WinmmReader::new(),
            devices: Vec::new(),
            dev: None,
            pad: None,
            engine: None,
            touchpad: None,
            leds: G27Leds::new(),
            last_led_mask: 0,
            running: false,
            rumble: (0, 0),
            events: 0,
            rest: None,
            raw: None,
            capture: None,
            axis_capture: None,
            test_until: None,
            test_level: 0,
            retry_at: now,
            last_scan: now - Duration::from_secs(2),
            last_status: now - Duration::from_secs(1),
            ticks_in_sec: 0,
            last_hz_time: now,
            measured_hz: 250,
        }
    }

    fn log(&self, msg: impl Into<String>) {
        (self.emit)(WorkerEvent::Log {
            message: msg.into(),
        });
    }

    fn err(&self, msg: impl Into<String>) {
        (self.emit)(WorkerEvent::Error {
            message: msg.into(),
        });
    }

    fn emit_config(&self) {
        (self.emit)(WorkerEvent::Config(ConfigPayload {
            settings: self.store.settings.clone(),
            mapping: self.store.mapping.clone(),
            profiles: self.store.profile_names(),
        }));
    }

    fn stop_engine(&mut self) {
        self.test_until = None;
        if let Some(mut eng) = self.engine.take() {
            eng.stop();
        }
    }

    fn open_engine(&mut self) {
        let s = &self.store.settings;
        let needed = s.vibration > 0
            || (s.centering == "spring" && s.force > 0)
            || s.centering == "native";
        if !needed {
            return;
        }
        let (eng, note) = start_engine(s);
        if let Some(e) = eng {
            if s.centering == "native" && e.name() == "logitech" {
                self.log(
                    "El SDK no confirma el autocentrado nativo. Usa Resorte para dureza controlada.",
                );
            }
            self.engine = Some(e);
        } else {
            self.log(format!("Fuerza no disponible: {note}"));
        }
    }

    fn start(&mut self) -> Result<(), String> {
        if self.running {
            return Ok(());
        }
        if self.dev.is_none() {
            return Err("Conecta el G27 antes de iniciar.".into());
        }
        self.stop_engine();
        match VirtualGamepad::connect() {
            Ok(pad) => {
                self.pad = Some(pad);
                self.open_engine();
                self.running = true;
                self.rest = None;
                self.rumble = (0, 0);
                self.log("Puente nativo Rust iniciado (250 Hz). Suelta los pedales y abre Chiaki-ng.");
                Ok(())
            }
            Err(e) => {
                self.stop();
                Err(e)
            }
        }
    }

    fn stop(&mut self) {
        self.running = false;
        if let Some(tp) = &mut self.touchpad {
            if let Err(e) = tp.update(false) {
                self.log(format!("Error al liberar el panel táctil: {e}"));
            }
        }
        self.stop_engine();
        if let Some(mut pad) = self.pad.take() {
            pad.reset();
        }
        self.rumble = (0, 0);
    }

    fn update_settings(&mut self, settings: Settings) -> Result<(), String> {
        let prev = self.store.settings.clone();
        let new = settings.validate()?;
        let rebuild = prev.force != new.force
            || prev.centering != new.centering
            || prev.engine != new.engine;
        if prev.device != new.device {
            self.stop();
            self.dev = None;
            self.last_scan = Instant::now() - Duration::from_secs(2);
        }
        self.store.settings = new.clone();
        self.store.save()?;
        if rebuild || self.test_until.is_some() {
            self.stop_engine();
            if self.running {
                self.open_engine();
            }
        } else if let Some(eng) = &mut self.engine {
            eng.update_live(new.vibration, new.vibration_min, new.vibration_mode);
        }
        self.emit_config();
        Ok(())
    }

    fn handle_command(&mut self, cmd: WorkerCommand) -> Result<bool, String> {
        match cmd {
            WorkerCommand::Quit => return Ok(true),
            WorkerCommand::RequestConfig => self.emit_config(),
            WorkerCommand::Start => self.start()?,
            WorkerCommand::Stop => {
                self.stop();
                self.log("Puente detenido; efectos liberados.");
            }
            WorkerCommand::UpdateSettings(s) => self.update_settings(s)?,
            WorkerCommand::Defaults => {
                self.update_settings(Settings::default())?;
                self.log("Ajustes restaurados: dureza 16, vibración 80, umbral 0. Mapeo conservado.");
            }
            WorkerCommand::ResetMapping => {
                self.store.mapping = Mapping::default();
                self.store.save()?;
                self.rest = None;
                self.emit_config();
                self.log("Mapeo original restaurado.");
            }
            WorkerCommand::MapButton { button, target } => {
                if !(1..=32).contains(&button) {
                    return Err("Botón fuera de rango".into());
                }
                let mut candidate = self.store.mapping.clone();
                if let Some(t) = target.filter(|s| !s.is_empty()) {
                    candidate.buttons.insert(button.to_string(), t);
                } else {
                    candidate.buttons.remove(&button.to_string());
                }
                self.store.mapping = candidate.validate()?;
                self.store.save()?;
                self.emit_config();
            }
            WorkerCommand::CaptureButton { target } => {
                let Some(raw) = self.raw else {
                    return Err("No hay volante conectado para detectar botones.".into());
                };
                if !TARGETS.contains(&target.as_str()) {
                    return Err("Destino no válido".into());
                }
                self.capture = Some(ButtonCapture {
                    target: target.clone(),
                    deadline: Instant::now() + Duration::from_secs(10),
                    previous_mask: raw.buttons,
                });
                self.log(format!(
                    "Pulsa el botón físico para asignar {target} (10 s)."
                ));
            }
            WorkerCommand::CancelCapture => {
                self.capture = None;
                self.axis_capture = None;
            }
            WorkerCommand::SetAxes(axes) => {
                let mut candidate = self.store.mapping.clone();
                candidate.axes = axes;
                self.store.mapping = candidate.validate()?;
                self.store.save()?;
                self.rest = None;
                self.emit_config();
            }
            WorkerCommand::LearnAxis { role } => {
                let Some(raw) = self.raw else {
                    return Err("Conecta el volante para detectar los ejes.".into());
                };
                if !["wheel", "gas", "brake"].contains(&role.as_str()) {
                    return Err("Rol de eje no válido".into());
                }
                let mut lo = BTreeMap::new();
                let mut hi = BTreeMap::new();
                for &a in &AXES {
                    lo.insert(a, raw.axis(a));
                    hi.insert(a, raw.axis(a));
                }
                let label = match role.as_str() {
                    "wheel" => "el volante",
                    "gas" => "el acelerador",
                    _ => "el freno",
                };
                self.axis_capture = Some(AxisCapture {
                    role,
                    deadline: Instant::now() + Duration::from_secs(4),
                    lo,
                    hi,
                });
                self.log(format!("Mueve solo {label} durante 4 segundos."));
            }
            WorkerCommand::Calibrate => {
                self.rest = None;
                self.log("Reposo de pedales recalibrado con su posición actual.");
            }
            WorkerCommand::TestVibration { level } => {
                if self.dev.is_none() {
                    return Err("Conecta el volante para probar vibración.".into());
                }
                if ![5, 15, 60, 130, 255].contains(&level) {
                    return Err("Nivel de prueba no válido".into());
                }
                if self.engine.is_none() {
                    self.open_engine();
                }
                if !self.engine.as_ref().is_some_and(|e| e.ready()) {
                    return Err("No hay motor de fuerza disponible.".into());
                }
                self.test_level = level;
                self.test_until = Some(Instant::now() + Duration::from_millis(1500));
                self.log(format!("Prueba de vibración: {level}/255 durante 1,5 s."));
            }
            WorkerCommand::SaveProfile { name } => {
                let trimmed = name.trim().to_string();
                if trimmed.is_empty() || trimmed.chars().count() > 50 {
                    return Err("Nombre de perfil: 1 a 50 caracteres.".into());
                }
                self.store.profiles.insert(
                    trimmed.clone(),
                    Profile {
                        settings: self.store.settings.clone(),
                        mapping: self.store.mapping.clone(),
                    },
                );
                self.store.save()?;
                self.emit_config();
                self.log(format!("Perfil guardado: {trimmed}"));
            }
            WorkerCommand::LoadProfile { name } => {
                let profile = self
                    .store
                    .profiles
                    .get(&name)
                    .cloned()
                    .ok_or_else(|| format!("Perfil no encontrado: {name}"))?;
                self.store.mapping = profile.mapping;
                self.rest = None;
                self.update_settings(profile.settings)?;
                self.log(format!("Perfil cargado: {name}"));
            }
            WorkerCommand::DeleteProfile { name } => {
                self.store.profiles.remove(&name);
                self.store.save()?;
                self.emit_config();
                self.log(format!("Perfil eliminado: {name}"));
            }
            WorkerCommand::ImportMap { path } => {
                let meta = fs::metadata(&path).map_err(|e| e.to_string())?;
                if meta.len() > 1_000_000 {
                    return Err("Archivo demasiado grande".into());
                }
                let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
                let clean = text.trim_start_matches('\u{feff}');
                let parsed: Mapping = serde_json::from_str(clean)
                    .map_err(|e| format!("JSON de mapeo inválido: {e}"))?;
                self.store.mapping = parsed.validate()?;
                self.store.save()?;
                self.rest = None;
                self.emit_config();
                self.log("Mapeo importado.");
            }
        }
        Ok(false)
    }

    fn tick(&mut self) -> Result<(), String> {
        let now = Instant::now();
        self.ticks_in_sec += 1;
        if now.duration_since(self.last_hz_time) >= Duration::from_secs(1) {
            self.measured_hz = self.ticks_in_sec;
            self.ticks_in_sec = 0;
            self.last_hz_time = now;
        }

        // Expiración de captura de botón
        if let Some(cap) = &self.capture {
            if now >= cap.deadline {
                self.capture = None;
                self.log("Detección finalizada sin pulsación.");
            }
        }

        // Escaneo de dispositivos cada 1 s
        if now.duration_since(self.last_scan) >= Duration::from_secs(1) {
            self.last_scan = now;
            self.devices = self.winmm.devices();
            let found = pick_device(&self.devices, self.store.settings.device);
            if found != self.dev {
                self.stop_engine();
                self.rest = None;
                self.rumble = (0, 0);
                if let Some(pad) = &mut self.pad {
                    pad.reset();
                }
                self.dev = found.clone();
                if let Some(d) = found {
                    self.log(format!("G27 conectado: {}", d.name));
                } else {
                    self.log("Volante desconectado. Esperando reconexión…");
                }
                self.retry_at = now;
            }
        }

        self.raw = self.dev.as_ref().and_then(|d| self.winmm.read(d.id));

        if self.raw.is_none() {
            if let Some(tp) = &mut self.touchpad {
                let _ = tp.update(false);
            }
            self.leds.disconnect();
            self.last_led_mask = 0;
            self.axis_capture = None;
            if self.engine.is_some() {
                self.stop_engine();
                self.rumble = (0, 0);
            }
            if let Some(pad) = &mut self.pad {
                pad.reset();
            }
            self.rest = None;
        }

        // Leer rumble lock-free del mando virtual
        if let Some(pad) = &self.pad {
            self.rumble = pad.rumble.load();
            self.events = pad.rumble.events();
        }

        // Reintentar motor de fuerza si se desconectó
        if self.running
            && self.raw.is_some()
            && !self.engine.as_ref().is_some_and(|e| e.ready())
            && now >= self.retry_at
        {
            self.stop_engine();
            self.open_engine();
            self.retry_at = now + Duration::from_secs(3);
        }

        // Fin de prueba de vibración
        if let Some(until) = self.test_until {
            if now >= until {
                self.test_until = None;
                if let Some(eng) = &mut self.engine {
                    eng.set_rumble((0, 0));
                    eng.stop_effects();
                }
                if !self.running {
                    self.stop_engine();
                }
            }
        }

        // Actualizar motor de fuerza
        if let Some(eng) = &mut self.engine {
            let r = if self.test_until.is_some() {
                (self.test_level, 0)
            } else {
                self.rumble
            };
            eng.set_rumble(r);
            eng.tick()?;
        }

        let mut report = ReportPayload::default();

        if let Some(raw) = self.raw {
            let axes = &self.store.mapping.axes;
            let (rest_gas, rest_brake) = *self
                .rest
                .get_or_insert((raw.axis(&axes.gas), raw.axis(&axes.brake)));
            let wanted = mapped_buttons(&raw, &self.store.mapping);
            let (rx, ry) = right_stick(&wanted);
            let ly = stick_y(&wanted);
            let wheel_val = steering(raw.axis(&axes.wheel), &self.store.settings);
            let gas_val = pedal_trigger(raw.axis(&axes.gas), rest_gas)
                .max(if wanted.contains("TRIGGER_R2") { 255 } else { 0 });
            let brake_val = pedal_trigger(raw.axis(&axes.brake), rest_brake)
                .max(if wanted.contains("TRIGGER_L2") { 255 } else { 0 });

            report = ReportPayload {
                wheel: wheel_val,
                gas: gas_val,
                brake: brake_val,
                left_y: ly,
                right_x: rx,
                right_y: ry,
                targets: wanted.iter().cloned().collect(),
                buttons: pressed_numbers(raw.buttons),
            };

            // Actualizar LEDs físicos del G27 por HID compartido (funciona en Chiaki, ATS, ETS2 y escritorio)
            let mask = compute_led_mask(&self.store.settings.led_mode, gas_val, self.rumble);
            self.leds.set_mask(mask);
            self.last_led_mask = mask;

            if self.running {
                if let Some(pad) = &mut self.pad {
                    pad.update(wheel_val, ly, rx, ry, brake_val, gas_val, &wanted)?;
                }
                let tp_pressed = wanted.contains("TOUCHPAD");
                if tp_pressed && self.touchpad.is_none() {
                    self.touchpad = Some(TouchpadKey::new());
                }
                if let Some(tp) = &mut self.touchpad {
                    tp.update(tp_pressed)?;
                }
            }

            // Captura de botón físico por flanco de subida
            if let Some(cap) = &mut self.capture {
                let rising = raw.buttons & !cap.previous_mask;
                let pressed = pressed_numbers(rising);
                if let Some(&btn) = pressed.first() {
                    let target = cap.target.clone();
                    self.capture = None;
                    let _ = self.handle_command(WorkerCommand::MapButton {
                        button: btn,
                        target: Some(target),
                    });
                    self.log(format!("Botón {btn} asignado."));
                } else {
                    cap.previous_mask = raw.buttons;
                }
            }

            // Detección de eje
            if let Some(ac) = &mut self.axis_capture {
                for &a in &AXES {
                    let v = raw.axis(a);
                    ac.lo.entry(a).and_modify(|m| *m = (*m).min(v));
                    ac.hi.entry(a).and_modify(|m| *m = (*m).max(v));
                }
                if now >= ac.deadline {
                    let best = AXES
                        .iter()
                        .copied()
                        .max_by_key(|a| ac.hi[a].saturating_sub(ac.lo[a]))
                        .unwrap_or("X");
                    let span = ac.hi[best].saturating_sub(ac.lo[best]);
                    let role = ac.role.clone();
                    self.axis_capture = None;
                    if span > 12000 {
                        match role.as_str() {
                            "wheel" => self.store.mapping.axes.wheel = best.to_string(),
                            "gas" => self.store.mapping.axes.gas = best.to_string(),
                            _ => self.store.mapping.axes.brake = best.to_string(),
                        }
                        let _ = self.store.save();
                        self.rest = None;
                        self.emit_config();
                        self.log(format!("Eje detectado: {role} → {best}"));
                    } else {
                        self.log("Movimiento insuficiente; asignación conservada.");
                    }
                }
            }
        }

        // Emitir estado a ~30 FPS (cada 33 ms) para animaciones súper fluidas en la UI
        if now.duration_since(self.last_status) >= Duration::from_millis(33) {
            self.last_status = now;
            let status = StatusPayload {
                connected: self.raw.is_some(),
                running: self.running,
                device: self.dev.clone(),
                devices: self.devices.clone(),
                report,
                raw: self.raw,
                rumble: self.rumble,
                events: self.events,
                force: self.engine.as_ref().is_some_and(|e| e.ready()),
                spring: self.engine.as_ref().is_some_and(|e| e.spring_on()),
                engine: self
                    .engine
                    .as_ref()
                    .map(|e| e.name().to_string())
                    .unwrap_or_default(),
                capture: self.capture.is_some() || self.axis_capture.is_some(),
                capture_target: self.capture.as_ref().map(|c| c.target.clone()),
                testing: self.test_until.is_some(),
                led_mask: self.last_led_mask,
                hz: self.measured_hz,
            };
            (self.emit)(WorkerEvent::Status(status));
        }

        Ok(())
    }
}

struct TimerResolutionGuard;

impl TimerResolutionGuard {
    fn new() -> Self {
        #[cfg(windows)]
        unsafe {
            windows_sys::Win32::Media::timeBeginPeriod(1);
        }
        Self
    }
}

impl Drop for TimerResolutionGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            windows_sys::Win32::Media::timeEndPeriod(1);
        }
    }
}

fn run_worker<F: Fn(WorkerEvent)>(data_dir: PathBuf, rx: Receiver<WorkerCommand>, emit: F) {
    let _timer_guard = TimerResolutionGuard::new();
    let mut state = WorkerState::new(&data_dir, emit);
    state.emit_config();
    if !state.store.warning.is_empty() {
        state.log(state.store.warning.clone());
    }

    let step = Duration::from_millis(4);
    let mut next_tick = Instant::now();

    loop {
        let mut quit = false;
        while let Ok(cmd) = rx.try_recv() {
            match state.handle_command(cmd) {
                Ok(true) => {
                    quit = true;
                    break;
                }
                Ok(false) => {}
                Err(e) => state.err(e),
            }
        }
        if quit {
            break;
        }
        if let Err(e) = state.tick() {
            state.stop();
            state.err(format!("Puente detenido: {e}"));
            std::thread::sleep(Duration::from_millis(250));
            next_tick = Instant::now();
            continue;
        }

        next_tick += step;
        let now = Instant::now();
        if next_tick > now {
            std::thread::sleep(next_tick - now);
        } else if now.duration_since(next_tick) > Duration::from_millis(20) {
            // Resincronizar si hubo una pausa del sistema o un driver bloqueado
            next_tick = now;
        }
    }

    state.stop();
    state.leds.turn_off();
}

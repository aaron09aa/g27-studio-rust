use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const AXES: [&str; 6] = ["X", "Y", "Z", "R", "U", "V"];
pub const G27_PIDS: [u16; 5] = [0xC29B, 0xC299, 0xC29A, 0xC294, 0xC298];

pub const TARGETS: [&str; 24] = [
    "XUSB_GAMEPAD_A",
    "XUSB_GAMEPAD_B",
    "XUSB_GAMEPAD_X",
    "XUSB_GAMEPAD_Y",
    "XUSB_GAMEPAD_LEFT_SHOULDER",
    "XUSB_GAMEPAD_RIGHT_SHOULDER",
    "XUSB_GAMEPAD_BACK",
    "XUSB_GAMEPAD_START",
    "XUSB_GAMEPAD_LEFT_THUMB",
    "XUSB_GAMEPAD_RIGHT_THUMB",
    "LS_UP",
    "LS_DOWN",
    "XUSB_GAMEPAD_GUIDE",
    "TRIGGER_R2",
    "TRIGGER_L2",
    "XUSB_GAMEPAD_DPAD_UP",
    "XUSB_GAMEPAD_DPAD_DOWN",
    "XUSB_GAMEPAD_DPAD_LEFT",
    "XUSB_GAMEPAD_DPAD_RIGHT",
    "RS_UP",
    "RS_DOWN",
    "RS_LEFT",
    "RS_RIGHT",
    "TOUCHPAD",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Settings {
    #[serde(default = "default_force")]
    pub force: i32,
    #[serde(default = "default_vibration")]
    pub vibration: i32,
    #[serde(default)]
    pub vibration_min: i32,
    #[serde(default = "default_vibration_mode")]
    pub vibration_mode: String,
    #[serde(default = "default_centering")]
    pub centering: String,
    #[serde(default = "default_engine")]
    pub engine: String,
    #[serde(default)]
    pub deadzone: i32,
    #[serde(default = "default_sensitivity")]
    pub sensitivity: i32,
    #[serde(default)]
    pub invert: bool,
    #[serde(default)]
    pub device: Option<u32>,
    #[serde(default = "default_led_mode")]
    pub led_mode: String,
}

fn default_force() -> i32 {
    16
}
fn default_vibration() -> i32 {
    80
}
fn default_vibration_mode() -> String {
    "scaled".to_string()
}
fn default_centering() -> String {
    "spring".to_string()
}
fn default_engine() -> String {
    "auto".to_string()
}
fn default_sensitivity() -> i32 {
    100
}
fn default_led_mode() -> String {
    "throttle".to_string()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            force: 16,
            vibration: 80,
            vibration_min: 0,
            vibration_mode: "scaled".to_string(),
            centering: "spring".to_string(),
            engine: "auto".to_string(),
            deadzone: 0,
            sensitivity: 100,
            invert: false,
            device: None,
            led_mode: "throttle".to_string(),
        }
    }
}

impl Settings {
    pub fn validate(self) -> Result<Self, String> {
        if !(0..=20).contains(&self.force) {
            return Err("Valor fuera de rango: force".into());
        }
        if !(0..=100).contains(&self.vibration) {
            return Err("Valor fuera de rango: vibration".into());
        }
        if !(0..=100).contains(&self.vibration_min) {
            return Err("Valor fuera de rango: vibration_min".into());
        }
        if !(0..=25).contains(&self.deadzone) {
            return Err("Valor fuera de rango: deadzone".into());
        }
        if !(25..=200).contains(&self.sensitivity) {
            return Err("Valor fuera de rango: sensitivity".into());
        }
        if !["spring", "native", "off"].contains(&self.centering.as_str()) {
            return Err("Opción desconocida: centering".into());
        }
        if !["auto", "sdl", "logitech"].contains(&self.engine.as_str()) {
            return Err("Opción desconocida: engine".into());
        }
        if !["scaled", "max", "buzz", "square", "dirt", "bumpy", "shake"]
            .contains(&self.vibration_mode.as_str())
        {
            return Err("Opción desconocida: vibration_mode".into());
        }
        if !["throttle", "always", "rumble", "off"].contains(&self.led_mode.as_str()) {
            return Err("Opción desconocida: led_mode".into());
        }
        if let Some(dev) = self.device {
            if dev > 15 {
                return Err("Dispositivo no válido".into());
            }
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AxesConfig {
    pub wheel: String,
    pub gas: String,
    pub brake: String,
}

impl Default for AxesConfig {
    fn default() -> Self {
        Self {
            wheel: "X".to_string(),
            gas: "Y".to_string(),
            brake: "R".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Mapping {
    #[serde(default)]
    pub device: Option<u32>,
    #[serde(default)]
    pub axes: AxesConfig,
    #[serde(default = "default_buttons")]
    pub buttons: BTreeMap<String, String>,
}

fn default_buttons() -> BTreeMap<String, String> {
    let pairs = [
        ("1", "XUSB_GAMEPAD_A"),
        ("2", "XUSB_GAMEPAD_X"),
        ("3", "XUSB_GAMEPAD_B"),
        ("4", "XUSB_GAMEPAD_Y"),
        ("5", "XUSB_GAMEPAD_RIGHT_SHOULDER"),
        ("6", "XUSB_GAMEPAD_LEFT_SHOULDER"),
        ("9", "XUSB_GAMEPAD_BACK"),
        ("10", "XUSB_GAMEPAD_START"),
        ("11", "XUSB_GAMEPAD_RIGHT_THUMB"),
        ("12", "XUSB_GAMEPAD_LEFT_THUMB"),
    ];
    pairs
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

impl Default for Mapping {
    fn default() -> Self {
        Self {
            device: None,
            axes: AxesConfig::default(),
            buttons: default_buttons(),
        }
    }
}

impl Mapping {
    pub fn validate(self) -> Result<Self, String> {
        if !AXES.contains(&self.axes.wheel.as_str())
            || !AXES.contains(&self.axes.gas.as_str())
            || !AXES.contains(&self.axes.brake.as_str())
        {
            return Err("Ejes no válidos".into());
        }
        for (k, v) in &self.buttons {
            let n: u32 = k.parse().map_err(|_| "Asignación no válida".to_string())?;
            if !(1..=32).contains(&n) || !TARGETS.contains(&v.as_str()) {
                return Err("Asignación no válida".into());
            }
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub settings: Settings,
    pub mapping: Mapping,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedData {
    settings: Settings,
    mapping: Mapping,
    #[serde(default)]
    profiles: BTreeMap<String, Profile>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawPersistedData {
    #[serde(default)]
    settings: Option<serde_json::Value>,
    #[serde(default)]
    mapping: Option<serde_json::Value>,
    #[serde(default)]
    profiles: Option<serde_json::Value>,
}

pub struct Store {
    pub path: PathBuf,
    pub settings: Settings,
    pub mapping: Mapping,
    pub profiles: BTreeMap<String, Profile>,
    pub warning: String,
}

impl Store {
    fn backup_corrupt(path: &Path) -> Option<PathBuf> {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let mut candidate = path.with_extension(format!("json.bak-{ts}"));
        let mut suffix = 1u32;
        while candidate.exists() {
            candidate = path.with_extension(format!("json.bak-{ts}-{suffix}"));
            suffix += 1;
        }
        fs::copy(path, &candidate).ok().map(|_| candidate)
    }

    pub fn load(root: &Path) -> Self {
        let _ = fs::create_dir_all(root);
        let path = root.join("settings.json");
        let mut store = Self {
            path: path.clone(),
            settings: Settings::default(),
            mapping: Mapping::default(),
            profiles: BTreeMap::new(),
            warning: String::new(),
        };
        if !path.exists() {
            return store;
        }
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                store.warning = format!("No se pudo leer settings.json: {e}");
                return store;
            }
        };
        let clean = text.trim_start_matches('\u{feff}');
        let raw = match serde_json::from_str::<RawPersistedData>(clean) {
            Ok(r) => r,
            Err(e) => {
                let bak = Self::backup_corrupt(&path);
                store.warning = match bak {
                    Some(b) => format!(
                        "Configuración dañada (respaldo guardado en {}): {e}",
                        b.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    None => format!(
                        "Configuración dañada (no se pudo crear respaldo); se cargaron valores por defecto: {e}"
                    ),
                };
                return store;
            }
        };

        let mut warnings = Vec::new();
        let mut had_error = false;

        if let Some(val) = raw.settings {
            match serde_json::from_value::<Settings>(val)
                .and_then(|s| s.validate().map_err(serde::de::Error::custom))
            {
                Ok(s) => store.settings = s,
                Err(e) => {
                    had_error = true;
                    warnings.push(format!("ajustes inválidos ({e})"));
                }
            }
        }

        if let Some(val) = raw.mapping {
            match serde_json::from_value::<Mapping>(val)
                .and_then(|m| m.validate().map_err(serde::de::Error::custom))
            {
                Ok(m) => store.mapping = m,
                Err(e) => {
                    had_error = true;
                    warnings.push(format!("mapeo inválido ({e})"));
                }
            }
        }

        match raw.profiles {
            None | Some(serde_json::Value::Null) => {}
            Some(serde_json::Value::Object(map)) => {
                for (name, val) in map {
                    let parsed = serde_json::from_value::<Profile>(val)
                        .map_err(|e| e.to_string())
                        .and_then(|p| {
                            Ok(Profile {
                                settings: p.settings.validate()?,
                                mapping: p.mapping.validate()?,
                            })
                        });
                    match parsed {
                        Ok(p) => {
                            store.profiles.insert(name, p);
                        }
                        Err(e) => {
                            had_error = true;
                            warnings.push(format!("perfil '{name}' omitido ({e})"));
                        }
                    }
                }
            }
            Some(_) => {
                had_error = true;
                warnings.push("sección 'profiles' con formato inválido omitida".into());
            }
        }

        if had_error {
            let bak = Self::backup_corrupt(&path);
            store.warning = match bak {
                Some(b) => format!(
                    "Se recuperó parcialmente la configuración (respaldo en {}): {}",
                    b.file_name().unwrap_or_default().to_string_lossy(),
                    warnings.join("; ")
                ),
                None => format!(
                    "Se recuperó parcialmente la configuración (no se pudo crear respaldo): {}",
                    warnings.join("; ")
                ),
            };
        }
        store
    }

    pub fn save(&self) -> Result<(), String> {
        let data = PersistedData {
            settings: self.settings.clone(),
            mapping: self.mapping.clone(),
            profiles: self.profiles.clone(),
        };
        let content = serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?;
        let tmp = self.path.with_extension("tmp");
        fs::write(&tmp, content).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &self.path).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn profile_names(&self) -> Vec<String> {
        self.profiles.keys().cloned().collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DeviceInfo {
    pub id: u32,
    pub name: String,
    pub mid: u16,
    pub pid: u16,
    pub buttons: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq)]
pub struct RawState {
    #[serde(rename = "X")]
    pub x: u32,
    #[serde(rename = "Y")]
    pub y: u32,
    #[serde(rename = "Z")]
    pub z: u32,
    #[serde(rename = "R")]
    pub r: u32,
    #[serde(rename = "U")]
    pub u: u32,
    #[serde(rename = "V")]
    pub v: u32,
    pub pov: u32,
    pub buttons: u32,
}

impl RawState {
    pub fn axis(&self, name: &str) -> u32 {
        match name {
            "X" => self.x,
            "Y" => self.y,
            "Z" => self.z,
            "R" => self.r,
            "U" => self.u,
            "V" => self.v,
            _ => 32768,
        }
    }
}

// ------------------------------------------------------------------ Lógica pura

pub fn steering(raw: u32, settings: &Settings) -> i16 {
    let mut x = ((raw as f64 - 32768.0) / 32767.0).clamp(-1.0, 1.0);
    let dz = settings.deadzone as f64 / 100.0;
    if dz < 1.0 {
        let sign = if x < 0.0 { -1.0 } else { 1.0 };
        x = ((x.abs() - dz).max(0.0) / (1.0 - dz)) * sign;
    }
    let dir = if settings.invert { -1.0 } else { 1.0 };
    x *= (settings.sensitivity as f64 / 100.0) * dir;
    (x.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

pub fn pedal_trigger(raw: u32, rest: u32) -> u8 {
    let travel = rest.max(65535u32.saturating_sub(rest)).max(1) as f64;
    let diff = (raw as f64 - rest as f64).abs();
    ((diff * 255.0 / travel).round().clamp(0.0, 255.0)) as u8
}

pub fn pov_buttons(pov: u32) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if (pov & 0xFFFF) == 0xFFFF || pov > 35999 {
        return out;
    }
    let deg = pov as f64 / 100.0;
    for (heading, name) in [(0.0, "UP"), (90.0, "RIGHT"), (180.0, "DOWN"), (270.0, "LEFT")] {
        let diff = ((deg - heading + 180.0).rem_euclid(360.0) - 180.0).abs();
        if diff <= 45.0 {
            out.insert(format!("XUSB_GAMEPAD_DPAD_{name}"));
        }
    }
    out
}

pub fn pressed_numbers(mask: u32) -> Vec<u32> {
    (1..=32).filter(|&n| (mask & (1u32 << (n - 1))) != 0).collect()
}

pub fn mapped_buttons(state: &RawState, mapping: &Mapping) -> BTreeSet<String> {
    let mut out = pov_buttons(state.pov);
    for n in pressed_numbers(state.buttons) {
        if let Some(target) = mapping.buttons.get(&n.to_string()) {
            out.insert(target.clone());
        }
    }
    out
}

pub fn stick_y(wanted: &BTreeSet<String>) -> i16 {
    let up = wanted.contains("LS_UP");
    let down = wanted.contains("LS_DOWN");
    match (up, down) {
        (true, false) => 32767,
        (false, true) => -32768,
        _ => 0,
    }
}

pub fn right_stick(wanted: &BTreeSet<String>) -> (i16, i16) {
    let axis = |pos: &str, neg: &str| match (wanted.contains(pos), wanted.contains(neg)) {
        (true, false) => 32767,
        (false, true) => -32768,
        _ => 0,
    };
    (axis("RS_RIGHT", "RS_LEFT"), axis("RS_UP", "RS_DOWN"))
}

pub fn scaled_level(raw: f64, vibration: i32) -> i32 {
    if raw > 0.0 && vibration > 0 {
        ((vibration as f64) * raw.powf(0.7)).round().max(1.0) as i32
    } else {
        0
    }
}

pub fn effective_raw(rumble: (u8, u8), threshold: i32) -> f64 {
    let raw = rumble.0.max(rumble.1) as f64 / 255.0;
    if raw * 100.0 >= threshold as f64 {
        raw
    } else {
        0.0
    }
}

pub fn pick_device(devices: &[DeviceInfo], wanted: Option<u32>) -> Option<DeviceInfo> {
    if let Some(id) = wanted {
        return devices.iter().find(|d| d.id == id).cloned();
    }
    let score = |d: &DeviceInfo| -> i32 {
        let name = d.name.to_lowercase();
        if name.contains("xbox") || name.contains("xinput") || name.contains("virtual") {
            return -1;
        }
        if name.contains("g27") {
            return 3;
        }
        if d.mid == 0x046D && G27_PIDS.contains(&d.pid) {
            return 2;
        }
        if name.contains("logitech") || name.contains("racing wheel") {
            return 1;
        }
        0
    };
    devices
        .iter()
        .max_by_key(|d| score(d))
        .filter(|d| score(d) > 0)
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_defaults_and_validation() {
        let s = Settings::default();
        assert_eq!(s.force, 16);
        assert_eq!(s.vibration, 80);
        assert_eq!(s.vibration_min, 0);
        assert!(s.clone().validate().is_ok());

        let mut bad = s.clone();
        bad.force = 21;
        assert!(bad.validate().is_err());

        let mut bad_mode = s.clone();
        bad_mode.vibration_mode = "unknown".into();
        assert!(bad_mode.validate().is_err());
    }

    #[test]
    fn test_steering_deadzone_and_invert() {
        let mut s = Settings::default();
        assert_eq!(steering(32768, &s), 0);
        assert_eq!(steering(65535, &s), 32767);
        assert_eq!(steering(0, &s), -32767);

        s.deadzone = 10;
        assert_eq!(steering(32768 + 2000, &s), 0);
        assert!(steering(32768 + 5000, &s) > 0);

        s.deadzone = 0;
        s.invert = true;
        assert_eq!(steering(65535, &s), -32767);
    }

    #[test]
    fn test_right_stick_diagonals_and_cancel() {
        let mut w = BTreeSet::new();
        w.insert("RS_UP".into());
        w.insert("RS_RIGHT".into());
        assert_eq!(right_stick(&w), (32767, 32767));

        w.insert("RS_LEFT".into());
        assert_eq!(right_stick(&w), (0, 32767));
    }

    #[test]
    fn test_pedal_trigger() {
        assert_eq!(pedal_trigger(65535, 65535), 0);
        assert_eq!(pedal_trigger(0, 65535), 255);
        assert_eq!(pedal_trigger(0, 0), 0);
        assert_eq!(pedal_trigger(65535, 0), 255);
    }

    #[test]
    fn test_scaled_level() {
        assert_eq!(scaled_level(0.0, 80), 0);
        assert!(scaled_level(0.02, 80) >= 1);
        assert_eq!(scaled_level(1.0, 80), 80);
    }

    #[test]
    fn test_pick_device_ignores_xbox() {
        let devs = vec![
            DeviceInfo {
                id: 0,
                name: "Xbox 360 Controller".into(),
                mid: 0x045E,
                pid: 0x028E,
                buttons: 10,
            },
            DeviceInfo {
                id: 1,
                name: "Logitech G27 Racing Wheel USB".into(),
                mid: 0x046D,
                pid: 0xC29B,
                buttons: 23,
            },
        ];
        assert_eq!(pick_device(&devs, None).unwrap().id, 1);
    }

    #[test]
    fn test_store_roundtrip_and_corrupt_recovery() {
        let dir = std::env::temp_dir().join(format!("g27_rust_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut store = Store::load(&dir);
        store.settings.force = 12;
        store.profiles.insert(
            "Rally España".into(),
            Profile {
                settings: store.settings.clone(),
                mapping: store.mapping.clone(),
            },
        );
        store.save().unwrap();

        let reloaded = Store::load(&dir);
        assert_eq!(reloaded.settings.force, 12);
        assert!(reloaded.profiles.contains_key("Rally España"));

        fs::write(dir.join("settings.json"), "{corrupt").unwrap();
        let recovered = Store::load(&dir);
        assert_eq!(recovered.settings.force, 16);
        assert!(!recovered.warning.is_empty());
        let has_bak = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().starts_with("settings.json.bak-"));
        assert!(has_bak);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_invalid_profile_does_not_wipe_settings_or_mapping() {
        let dir = std::env::temp_dir().join(format!("g27_rust_partial_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let json = r#"{
            "settings": { "force": 11, "vibration": 75 },
            "mapping": { "axes": { "wheel": "X", "gas": "Y", "brake": "Z" }, "buttons": { "7": "TOUCHPAD" } },
            "profiles": {
                "Valido": {
                    "settings": { "force": 18 },
                    "mapping": { "axes": { "wheel": "X", "gas": "Y", "brake": "R" }, "buttons": {} }
                },
                "Corrupto": {
                    "settings": { "force": 999 },
                    "mapping": { "axes": { "wheel": "X", "gas": "Y", "brake": "R" }, "buttons": {} }
                }
            }
        }"#;
        fs::write(dir.join("settings.json"), json).unwrap();

        let store = Store::load(&dir);
        assert_eq!(store.settings.force, 11);
        assert_eq!(store.mapping.axes.brake, "Z");
        assert_eq!(store.mapping.buttons.get("7").map(String::as_str), Some("TOUCHPAD"));
        assert!(store.profiles.contains_key("Valido"));
        assert!(!store.profiles.contains_key("Corrupto"));
        assert!(!store.warning.is_empty());

        // Probar profiles: null y profiles: [] sin perder settings ni mapping
        fs::write(
            dir.join("settings.json"),
            r#"{"settings":{"force":9},"mapping":{"axes":{"wheel":"X","gas":"Y","brake":"R"},"buttons":{"3":"TOUCHPAD"}},"profiles":null}"#,
        )
        .unwrap();
        let store_null = Store::load(&dir);
        assert_eq!(store_null.settings.force, 9);
        assert_eq!(store_null.mapping.buttons.get("3").map(String::as_str), Some("TOUCHPAD"));
        assert!(store_null.warning.is_empty());

        fs::write(
            dir.join("settings.json"),
            r#"{"settings":{"force":14},"mapping":{"axes":{"wheel":"X","gas":"Y","brake":"R"},"buttons":{"4":"RS_UP"}},"profiles":[]}"#,
        )
        .unwrap();
        let store_arr = Store::load(&dir);
        assert_eq!(store_arr.settings.force, 14);
        assert_eq!(store_arr.mapping.buttons.get("4").map(String::as_str), Some("RS_UP"));
        assert!(!store_arr.warning.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}

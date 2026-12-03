use hidapi::{HidApi, HidDevice};
use std::time::{Duration, Instant};

const LOGITECH_VID: u16 = 0x046D;
const G27_PID: u16 = 0xC29B;

/// Calcula la máscara de 5 bits (0x00..=0x1F) para los 5 pares de LEDs del G27
/// a partir de un nivel normalizado 0..=255.
pub fn level_to_led_mask(level: u8) -> u8 {
    match level {
        0..=15 => 0x00,
        16..=63 => 0x01,   // 2 verdes
        64..=119 => 0x03,  // 4 verdes
        120..=175 => 0x07, // + 2 amarillos
        176..=224 => 0x0F, // + 2 amarillos
        _ => 0x1F,         // todos (incluidos los 2 rojos)
    }
}

/// Calcula la máscara de LEDs deseada según el modo elegido, el acelerador (0..=255)
/// y la vibración recibida.
pub fn compute_led_mask(mode: &str, gas: u8, rumble: (u8, u8)) -> u8 {
    match mode {
        "always" => 0x1F,
        "throttle" => level_to_led_mask(gas),
        "rumble" => level_to_led_mask(rumble.0.max(rumble.1)),
        _ => 0x00,
    }
}

/// Controlador HID no exclusivo para los LEDs de RPM del Logitech G27.
/// Al usar HID compartido no interfiere con el DirectInput/FFB de otros juegos (ATS, ETS2, etc.).
pub struct G27Leds {
    device: Option<HidDevice>,
    last_mask: Option<u8>,
    last_attempt: Instant,
}

impl G27Leds {
    pub fn new() -> Self {
        Self {
            device: None,
            last_mask: None,
            last_attempt: Instant::now() - Duration::from_secs(5),
        }
    }

    fn ensure_open(&mut self) -> bool {
        if self.device.is_some() {
            return true;
        }
        let now = Instant::now();
        if now.duration_since(self.last_attempt) < Duration::from_secs(2) {
            return false;
        }
        self.last_attempt = now;

        let Ok(api) = HidApi::new() else {
            return false;
        };

        // Buscar la interfaz HID del G27 (usage page Generic Desktop / Joystick o primera disponible)
        let mut preferred = None;
        let mut fallback = None;
        for info in api.device_list() {
            if info.vendor_id() == LOGITECH_VID && info.product_id() == G27_PID {
                if info.usage_page() == 0x01 && (info.usage() == 0x04 || info.usage() == 0x05) {
                    preferred = Some(info.path().to_owned());
                    break;
                }
                if fallback.is_none() {
                    fallback = Some(info.path().to_owned());
                }
            }
        }

        let target_path = preferred.or(fallback);
        if let Some(path) = target_path {
            if let Ok(dev) = api.open_path(&path) {
                self.device = Some(dev);
                self.last_mask = None;
                return true;
            }
        }
        false
    }

    /// Envía el comando HID de LEDs del G27 (`0xF8 0x12 <mask>`) solo si cambió la máscara.
    pub fn set_mask(&mut self, mask: u8) {
        let masked = mask & 0x1F;
        if self.last_mask == Some(masked) && self.device.is_some() {
            return;
        }
        if !self.ensure_open() {
            return;
        }
        if let Some(dev) = &self.device {
            // Report ID 0x00 + comando nativo Logitech G27 LED (7 bytes)
            let report = [0x00u8, 0xF8, 0x12, masked, 0x00, 0x00, 0x00, 0x00];
            if dev.write(&report).is_ok() {
                self.last_mask = Some(masked);
            } else {
                // Si se desconectó el USB, soltar el handle para reabrir al reconectar
                self.device = None;
                self.last_mask = None;
            }
        }
    }

    pub fn turn_off(&mut self) {
        if self.device.is_some() {
            let report = [0x00u8, 0xF8, 0x12, 0x00, 0x00, 0x00, 0x00, 0x00];
            if let Some(dev) = &self.device {
                let _ = dev.write(&report);
            }
        }
        self.last_mask = Some(0);
    }

    pub fn disconnect(&mut self) {
        self.device = None;
        self.last_mask = None;
    }
}

impl Default for G27Leds {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for G27Leds {
    fn drop(&mut self) {
        self.turn_off();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_led_masks() {
        assert_eq!(level_to_led_mask(0), 0x00);
        assert_eq!(level_to_led_mask(30), 0x01);
        assert_eq!(level_to_led_mask(90), 0x03);
        assert_eq!(level_to_led_mask(150), 0x07);
        assert_eq!(level_to_led_mask(200), 0x0F);
        assert_eq!(level_to_led_mask(255), 0x1F);

        assert_eq!(compute_led_mask("always", 0, (0, 0)), 0x1F);
        assert_eq!(compute_led_mask("off", 255, (255, 255)), 0x00);
        assert_eq!(compute_led_mask("throttle", 255, (0, 0)), 0x1F);
        assert_eq!(compute_led_mask("rumble", 0, (140, 0)), 0x07);
    }
}

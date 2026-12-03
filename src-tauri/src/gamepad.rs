use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;
use vigem_client::{Client, TargetId, XButtons, XGamepad, Xbox360Wired};

#[derive(Default)]
pub struct RumbleState {
    large: AtomicU8,
    small: AtomicU8,
    events: AtomicU64,
}

impl RumbleState {
    pub fn store(&self, large: u8, small: u8) {
        self.large.store(large, Ordering::Relaxed);
        self.small.store(small, Ordering::Relaxed);
        self.events.fetch_add(1, Ordering::Relaxed);
    }

    pub fn load(&self) -> (u8, u8) {
        (
            self.large.load(Ordering::Relaxed),
            self.small.load(Ordering::Relaxed),
        )
    }

    pub fn events(&self) -> u64 {
        self.events.load(Ordering::Relaxed)
    }

    pub fn reset(&self) {
        self.large.store(0, Ordering::Relaxed);
        self.small.store(0, Ordering::Relaxed);
    }
}

pub struct VirtualGamepad {
    target: Xbox360Wired<Client>,
    pub rumble: Arc<RumbleState>,
    notif_thread: Option<std::thread::JoinHandle<()>>,
}

impl VirtualGamepad {
    pub fn connect() -> Result<Self, String> {
        let client = Client::connect().map_err(|e| {
            format!("No se pudo conectar a ViGEmBus (¿está instalado?): {e:?}")
        })?;
        let mut target = Xbox360Wired::new(client, TargetId::XBOX360_WIRED);
        target
            .plugin()
            .map_err(|e| format!("No se pudo conectar el mando Xbox 360 virtual: {e:?}"))?;
        target
            .wait_ready()
            .map_err(|e| format!("El mando virtual no estuvo listo: {e:?}"))?;

        let rumble = Arc::new(RumbleState::default());
        let notif_thread = target.request_notification().ok().map(|req| {
            let rumble_cb = Arc::clone(&rumble);
            req.spawn_thread(move |_req, notif| {
                rumble_cb.store(notif.large_motor, notif.small_motor);
            })
        });

        Ok(Self {
            target,
            rumble,
            notif_thread,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        thumb_lx: i16,
        thumb_ly: i16,
        thumb_rx: i16,
        thumb_ry: i16,
        left_trigger: u8,
        right_trigger: u8,
        wanted: &BTreeSet<String>,
    ) -> Result<(), String> {
        let mut raw_buttons: u16 = 0;
        for target in wanted {
            let bit = match target.as_str() {
                "XUSB_GAMEPAD_DPAD_UP" => XButtons::UP,
                "XUSB_GAMEPAD_DPAD_DOWN" => XButtons::DOWN,
                "XUSB_GAMEPAD_DPAD_LEFT" => XButtons::LEFT,
                "XUSB_GAMEPAD_DPAD_RIGHT" => XButtons::RIGHT,
                "XUSB_GAMEPAD_START" => XButtons::START,
                "XUSB_GAMEPAD_BACK" => XButtons::BACK,
                "XUSB_GAMEPAD_LEFT_THUMB" => XButtons::LTHUMB,
                "XUSB_GAMEPAD_RIGHT_THUMB" => XButtons::RTHUMB,
                "XUSB_GAMEPAD_LEFT_SHOULDER" => XButtons::LB,
                "XUSB_GAMEPAD_RIGHT_SHOULDER" => XButtons::RB,
                "XUSB_GAMEPAD_GUIDE" => XButtons::GUIDE,
                "XUSB_GAMEPAD_A" => XButtons::A,
                "XUSB_GAMEPAD_B" => XButtons::B,
                "XUSB_GAMEPAD_X" => XButtons::X,
                "XUSB_GAMEPAD_Y" => XButtons::Y,
                _ => 0,
            };
            raw_buttons |= bit;
        }

        let report = XGamepad {
            buttons: XButtons::from(raw_buttons),
            left_trigger,
            right_trigger,
            thumb_lx,
            thumb_ly,
            thumb_rx,
            thumb_ry,
        };
        self.target
            .update(&report)
            .map_err(|e| format!("Error actualizando el mando virtual: {e:?}"))
    }

    pub fn reset(&mut self) {
        let _ = self.target.update(&XGamepad::default());
        self.rumble.reset();
    }
}

impl Drop for VirtualGamepad {
    fn drop(&mut self) {
        self.reset();
        let _ = self.target.unplug();
        if let Some(handle) = self.notif_thread.take() {
            let _ = handle.join();
        }
    }
}

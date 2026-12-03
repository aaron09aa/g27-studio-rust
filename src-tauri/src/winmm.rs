use crate::config::{DeviceInfo, RawState};

#[cfg(windows)]
use windows_sys::Win32::Media::Multimedia::{
    joyGetDevCapsW, joyGetNumDevs, joyGetPosEx, JOYCAPSW, JOYINFOEX,
};

#[cfg(windows)]
const JOY_RETURNALL: u32 = 0xFF;

pub struct WinmmReader;

impl WinmmReader {
    pub fn new() -> Self {
        Self
    }

    #[cfg(windows)]
    pub fn devices(&self) -> Vec<DeviceInfo> {
        let mut found = Vec::new();
        let count = unsafe { joyGetNumDevs() };
        for i in 0..count {
            let mut caps: JOYCAPSW = unsafe { std::mem::zeroed() };
            let res = unsafe {
                joyGetDevCapsW(
                    i as usize,
                    &mut caps as *mut JOYCAPSW,
                    std::mem::size_of::<JOYCAPSW>() as u32,
                )
            };
            if res != 0 {
                continue;
            }
            if self.read(i).is_none() {
                continue;
            }
            let pname = caps.szPname;
            let len = pname.iter().position(|&c| c == 0).unwrap_or(pname.len());
            let name = String::from_utf16_lossy(&pname[..len]);
            let mid = caps.wMid;
            let pid = caps.wPid;
            let buttons = caps.wNumButtons;
            found.push(DeviceInfo {
                id: i,
                name,
                mid,
                pid,
                buttons,
            });
        }
        found
    }

    #[cfg(not(windows))]
    pub fn devices(&self) -> Vec<DeviceInfo> {
        Vec::new()
    }

    #[cfg(windows)]
    pub fn read(&self, dev_id: u32) -> Option<RawState> {
        let mut info: JOYINFOEX = unsafe { std::mem::zeroed() };
        info.dwSize = std::mem::size_of::<JOYINFOEX>() as u32;
        info.dwFlags = JOY_RETURNALL;
        let res = unsafe { joyGetPosEx(dev_id, &mut info as *mut JOYINFOEX) };
        if res != 0 {
            return None;
        }
        Some(RawState {
            x: info.dwXpos,
            y: info.dwYpos,
            z: info.dwZpos,
            r: info.dwRpos,
            u: info.dwUpos,
            v: info.dwVpos,
            pov: info.dwPOV,
            buttons: info.dwButtons,
        })
    }

    #[cfg(not(windows))]
    pub fn read(&self, _dev_id: u32) -> Option<RawState> {
        None
    }
}

impl Default for WinmmReader {
    fn default() -> Self {
        Self::new()
    }
}

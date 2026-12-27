use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use smooth_platform::util;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "DesktopReveal";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub enabled: bool,
    /// 0 - single click, 1 - Ctrl+click, 2 - no mouse trigger.
    pub trigger: u8,
    pub primary: bool,
    pub hotkey: bool,
    pub animation: bool,
    pub respect_system: bool,
    /// Suppress native minimize animation only during our transition; opt in.
    pub suppress_native: bool,
    pub duration_ms: u32,
    /// 0 - nearest, 1 - left, 2 - right, 3 - up, 4 - down.
    pub direction: u8,
    pub margin: u32,
    pub max_windows: usize,
    pub excluded: String,
}
impl Default for Config {
    fn default() -> Self {
        Self { enabled: true, trigger: 0, primary: false, hotkey: false,
            animation: true, respect_system: true, suppress_native: false, duration_ms: 300, direction: 0,
            margin: 8, max_windows: 24, excluded: "cs2.exe".into() }
    }
}
impl Config {
    pub fn repair(&mut self) {
        self.trigger=self.trigger.min(2); self.direction=self.direction.min(4);
        self.duration_ms=self.duration_ms.clamp(80, 1200);
        self.margin=self.margin.clamp(0, 100);
        self.max_windows=self.max_windows.clamp(1, 48);
        self.excluded=self.excluded.split(|c| c==';'||c==',').map(str::trim).filter(|s| !s.is_empty() && s.len()<=128 && !s.contains(['\\','/',':'])).take(32).collect::<Vec<_>>().join("; ");
    }
    pub fn path() -> PathBuf {
        if let Some(p)=std::env::var_os("DESKTOP_REVEAL_HOME") { return PathBuf::from(p).join("config.json"); }
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("DesktopReveal").join("config.json")
    }
    pub fn load() -> Self { let mut s:Self=smooth_core::store::load(&Self::path());s.repair();s }
    pub fn save(&self) -> std::io::Result<()> { smooth_core::store::save(&Self::path(),self) }
}
pub fn autostart() -> bool { util::reg_text(HKEY_CURRENT_USER,RUN,NAME).is_some() }
pub fn set_autostart(on:bool)->windows::core::Result<()> {
    if on {
        let exe=std::env::current_exe().map_err(|e|windows::core::Error::new(windows::Win32::Foundation::E_FAIL,e.to_string()))?;
        util::reg_set_text(HKEY_CURRENT_USER,RUN,NAME,&format!("\"{}\" --background",exe.display()))
    } else {
        util::reg_delete(HKEY_CURRENT_USER,RUN,NAME); Ok(())
    }
}
#[test]
fn config_clamps_and_round_trips() {
    let mut c:Config=serde_json::from_str(r#"{"duration_ms":99999,"direction":35,"trigger":9,"max_windows":0,"excluded":"cs2.exe; C:/bad.exe"}"#).unwrap();
    c.repair(); assert_eq!((c.duration_ms,c.direction,c.trigger,c.max_windows),(1200,4,2,1));
    assert_eq!(c.excluded,"cs2.exe"); assert_eq!(serde_json::from_str::<Config>(&serde_json::to_string(&c).unwrap()).unwrap(),c);
    assert!(!Config::default().hotkey);
}

//! Optional, temporary reduction of Windows' own minimize/restore animation.
//! No registry writes. The helper is armed before the change and restores
//! the original enabled state even if the main process exits unexpectedly.
use std::{process::Command,os::windows::process::CommandExt,time::{SystemTime,UNIX_EPOCH}};
use windows::core::HSTRING;
use windows::Win32::{Foundation::*,System::Threading::*,UI::WindowsAndMessaging::*};

fn get()->Option<bool>{unsafe{
    let mut a=ANIMATIONINFO{cbSize:size_of::<ANIMATIONINFO>() as u32,iMinAnimate:0};
    SystemParametersInfoW(SPI_GETANIMATION,a.cbSize,Some((&mut a as *mut ANIMATIONINFO).cast()),SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).ok()?;
    Some(a.iMinAnimate!=0)
}}
fn set(on:bool)->bool{unsafe{
    let mut a=ANIMATIONINFO{cbSize:size_of::<ANIMATIONINFO>() as u32,iMinAnimate:on as i32};
    SystemParametersInfoW(SPI_SETANIMATION,a.cbSize,Some((&mut a as *mut ANIMATIONINFO).cast()),SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_ok()
}}
struct Event(HANDLE);
impl Drop for Event{fn drop(&mut self){unsafe{let _=CloseHandle(self.0);}}}
pub struct Prepared { done: Option<Event>, armed:Event }
impl Drop for Prepared{fn drop(&mut self){if let Some(done)=&self.done{unsafe{let _=SetEvent(done.0);}}}}
impl Prepared{
    /// Start and acknowledge the crash-recovery helper while the compositor
    /// is still moving. Do not change any Windows setting until activation.
    pub fn new()->Option<Self>{
        if get()!=Some(true){return None;}
        let name=format!("Local\\DesktopReveal.Native.{}.{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_nanos());
        unsafe{
            let done=Event(CreateEventW(None,true,false,&HSTRING::from(format!("{name}.done"))).ok()?);
            let ack=Event(CreateEventW(None,true,false,&HSTRING::from(format!("{name}.ack"))).ok()?);
            let armed=Event(CreateEventW(None,true,false,&HSTRING::from(format!("{name}.armed"))).ok()?);
            let prepared=Self{done:Some(done),armed};
            Command::new(std::env::current_exe().ok()?).args(["--restore-native-animation",&name]).creation_flags(CREATE_NO_WINDOW.0).spawn().ok()?;
            if WaitForSingleObject(ack.0,350)!=WAIT_OBJECT_0{return None;}
            Some(prepared)
        }
    }
    pub fn activate(mut self)->Option<Guard>{
        if get()!=Some(true){return None;}
        unsafe{SetEvent(self.armed.0).ok()?;}
        if !set(false){return None;}
        Some(Guard{done:self.done.take()?})
    }
}
pub struct Guard{done:Event}
impl Guard{
    pub fn disable()->Option<Guard>{Prepared::new()?.activate()}
}

impl Drop for Guard{fn drop(&mut self){
    // Signal only after restoration. If it fails, leave the helper armed.
    if get()==Some(true)||set(true){unsafe{let _=SetEvent(self.done.0);}}
}}
pub fn watchdog(name:&str){
    if !name.starts_with("Local\\DesktopReveal.Native.") {return;}
    unsafe{
        let rights=EVENT_MODIFY_STATE|SYNCHRONIZATION_ACCESS_RIGHTS(0x0010_0000);
        let Ok(done)=OpenEventW(rights,false,&HSTRING::from(format!("{name}.done")))else{return;};
        let done=Event(done);
        let Ok(ack)=OpenEventW(rights,false,&HSTRING::from(format!("{name}.ack")))else{return;};
        let ack=Event(ack);
        let Ok(armed)=OpenEventW(rights,false,&HSTRING::from(format!("{name}.armed")))else{return;};
        let armed=Event(armed);
        if SetEvent(ack.0).is_err(){return;}
        if WaitForSingleObject(done.0,2000)!=WAIT_OBJECT_0 && WaitForSingleObject(armed.0,0)==WAIT_OBJECT_0 && get()==Some(false){let _=set(true);}
    }
}

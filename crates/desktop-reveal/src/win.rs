use windows::core::{w, Result, BOOL};
use windows::Win32::{Foundation::*, Graphics::Dwm::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*};
use smooth_platform::util::{hwnd,id};
const CLASS: windows::core::PCWSTR = w!("DesktopReveal.Flight");
unsafe extern "system" fn flight_proc(h:HWND,m:u32,w:WPARAM,l:LPARAM)->LRESULT { unsafe { DefWindowProcW(h,m,w,l) } }
pub fn register() -> Result<()> { unsafe {
    let hi=GetModuleHandleW(None)?;
    let c=WNDCLASSW { lpfnWndProc:Some(flight_proc), hInstance:hi.into(), lpszClassName:CLASS, ..Default::default() };
    if RegisterClassW(&c)==0 { return Err(windows::core::Error::from_thread()); } Ok(())
} }
pub fn desktop_flight_window(x:i32,y:i32,w:i32,h:i32)->Result<isize>{ unsafe {
    let hi=GetModuleHandleW(None)?;
    let ex=WS_EX_NOREDIRECTIONBITMAP|WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE|WS_EX_TOPMOST|WS_EX_TRANSPARENT|WS_EX_LAYERED;
    let show=CreateWindowExW(ex,CLASS,w!(""),WS_POPUP,x,y,w,h,None,None,Some(hi.into()),None)?;
    let _=SetLayeredWindowAttributes(show,COLORREF(0),255,LWA_ALPHA);
    let on=BOOL(1); let _=DwmSetWindowAttribute(show,DWMWA_EXCLUDED_FROM_PEEK,(&on as *const BOOL).cast(),4);
    Ok(id(show))
} }
pub fn visible(h:isize,on:bool){unsafe{let _=ShowWindow(hwnd(h),if on {SW_SHOWNOACTIVATE}else{SW_HIDE});}}
pub fn destroy(h:isize){unsafe{let _=DestroyWindow(hwnd(h));}}

//! A transient, non-interactive handoff frame, retained only in RAM.
//! Captures only regions of the displayed animation at the last frame;
//! never writes, exports or continuously captures screen pixels.
use windows::core::{w,PCWSTR,Result};
use windows::Win32::{Foundation::*,Graphics::{Dwm::*,Gdi::*},System::LibraryLoader::GetModuleHandleW,UI::WindowsAndMessaging::*};
const CLASS:PCWSTR=w!("DesktopReveal.Handoff");
struct Pixels{dc:HDC,bitmap:HBITMAP,previous:HGDIOBJ,width:i32,height:i32}
impl Drop for Pixels{fn drop(&mut self){unsafe{
    SelectObject(self.dc,self.previous);
    let _=DeleteObject(self.bitmap.into());let _=DeleteDC(self.dc);
}}}
pub struct Cover{h:HWND,pixels:Box<Pixels>}
impl Drop for Cover{fn drop(&mut self){unsafe{
    if !self.h.0.is_null(){SetWindowLongPtrW(self.h,GWLP_USERDATA,0);let _=DestroyWindow(self.h);}
}}}
unsafe extern "system" fn proc(h:HWND,m:u32,w:WPARAM,l:LPARAM)->LRESULT{
    match m{
        WM_NCHITTEST=>LRESULT(HTTRANSPARENT as isize),
        WM_ERASEBKGND=>LRESULT(1),
        WM_PAINT=>{unsafe{
            let mut ps=PAINTSTRUCT::default();let dc=BeginPaint(h,&mut ps);
            let p=GetWindowLongPtrW(h,GWLP_USERDATA)as *const Pixels;
            if let Some(p)=p.as_ref(){let _=BitBlt(dc,0,0,p.width,p.height,Some(p.dc),0,0,SRCCOPY);}
            let _=EndPaint(h,&ps);
        }LRESULT(0)}
        _=>unsafe{DefWindowProcW(h,m,w,l)}
    }
}
pub fn register()->Result<()>{
    unsafe{let hi=GetModuleHandleW(None)?;let c=WNDCLASSW{lpfnWndProc:Some(proc),hInstance:hi.into(),lpszClassName:CLASS,..Default::default()};
        if RegisterClassW(&c)==0{return Err(windows::core::Error::from_thread())}Ok(())}
}
impl Cover{
    pub fn capture(regions:&[RECT])->Option<Self>{
        let rects:Vec<_>=regions.iter().copied().filter(|r|r.right>r.left&&r.bottom>r.top).collect();
        let bounds=RECT{left:rects.iter().map(|r|r.left).min()?,top:rects.iter().map(|r|r.top).min()?,right:rects.iter().map(|r|r.right).max()?,bottom:rects.iter().map(|r|r.bottom).max()?};
        let(w,h)=(bounds.right-bounds.left,bounds.bottom-bounds.top);
        // Keep capture local, bounded and short lived, including at unusual
        // display resolutions. Unsupported captures fall back to live DWM.
        if w<=0||h<=0||i64::from(w)*i64::from(h)>12_000_000{return None}
        unsafe{
            let screen=GetDC(None);if screen.0.is_null(){return None}
            let mem=CreateCompatibleDC(Some(screen));if mem.0.is_null(){ReleaseDC(None,screen);return None}
            let bitmap=CreateCompatibleBitmap(screen,w,h);if bitmap.0.is_null(){let _=DeleteDC(mem);ReleaseDC(None,screen);return None}
            let previous=SelectObject(mem,bitmap.into());if previous.0.is_null() || previous.0 as isize == -1 {let _=DeleteObject(bitmap.into());let _=DeleteDC(mem);ReleaseDC(None,screen);return None}
            let pixels=Box::new(Pixels{dc:mem,bitmap,previous,width:w,height:h});
            // Only the union of animated rectangles is read and painted.
            // CAPTUREBLT lets the ordinary desktop capture include composed
            // layered windows; system-protected areas remain protected.
            let mut ok=true;
            for r in &rects{let x=r.left-bounds.left;let y=r.top-bounds.top;
                if BitBlt(mem,x,y,r.right-r.left,r.bottom-r.top,Some(screen),r.left,r.top,ROP_CODE(SRCCOPY.0|CAPTUREBLT.0)).is_err(){ok=false;break}
            }
            ReleaseDC(None,screen);if !ok{return None}
            let hi=GetModuleHandleW(None).ok()?;
            let ex=WS_EX_LAYERED|WS_EX_TRANSPARENT|WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE|WS_EX_TOPMOST;
            let hwnd=CreateWindowExW(ex,CLASS,w!(""),WS_POPUP,bounds.left,bounds.top,w,h,None,None,Some(hi.into()),None).ok()?;
            let cover=Self{h:hwnd,pixels};
            let union=CreateRectRgn(0,0,0,0);
            if union.0.is_null(){return None}
            for r in &rects{
                let part=CreateRectRgn(r.left-bounds.left,r.top-bounds.top,r.right-bounds.left,r.bottom-bounds.top);
                if part.0.is_null(){let _=DeleteObject(union.into());return None}
                let c=CombineRgn(Some(union),Some(union),Some(part),RGN_OR);let _=DeleteObject(part.into());
                if c.0==0{let _=DeleteObject(union.into());return None}
            }
            if SetWindowRgn(hwnd,Some(union),false)==0{let _=DeleteObject(union.into());return None}
            let _=DwmSetWindowAttribute(hwnd,DWMWA_EXCLUDED_FROM_PEEK,(&windows::core::BOOL(1)as *const windows::core::BOOL).cast(),4);
            SetWindowLongPtrW(hwnd,GWLP_USERDATA,(&*cover.pixels as *const Pixels)as isize);
            SetLayeredWindowAttributes(hwnd,COLORREF(0),255,LWA_ALPHA).ok()?;
            SetWindowPos(hwnd,Some(HWND_TOPMOST),0,0,0,0,SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE|SWP_SHOWWINDOW).ok()?;
            let _=InvalidateRect(Some(hwnd),None,false);
            let _=UpdateWindow(hwnd);
            if !IsWindowVisible(hwnd).as_bool(){return None;}
            Some(cover)
        }
    }
    pub fn opacity(&self,alpha:u8){unsafe{let _=SetLayeredWindowAttributes(self.h,COLORREF(0),alpha,LWA_ALPHA);}}
}
#[cfg(test)]mod tests{
    #[test]fn capture_pixel_budget(){assert!(1920_i64*1080<12_000_000);assert!(7680_i64*4320>12_000_000);}
}

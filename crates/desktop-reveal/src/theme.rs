//! DesktopReveal settings: native, event-driven rendering of the supplied Figma design.
use std::{cell::{Cell,RefCell},collections::HashMap};
use windows::core::{w,BOOL,PCWSTR};
use windows::Win32::{Foundation::*,Graphics::{Dwm::*,Gdi::*},UI::{Controls::*,Input::KeyboardAndMouse::SetFocus,HiDpi::GetDpiForWindow,WindowsAndMessaging::*}};
pub const WIDTH:i32=664;
pub const HEIGHT:i32=808;
pub const MIN:usize=201;pub const MAX:usize=202;pub const CLOSE:usize=203;
const BG1:u32=0x10152b;const BG2:u32=0x100e23;
const CARD1:u32=0x20243d;const CARD2:u32=0x14162d;
const BORDER:u32=0x41496b;const FIELD:u32=0x10152c;
const TEXT:u32=0xf2f5ff;const MUTED:u32=0xc5d0ef;
const ACCENT:u32=0xd4e6ff;const INK:u32=0x121f48;
const CARDS:[(i32,i32,i32,i32);3]=[(21,113,622,212),(21,337,622,237),(21,586,622,117)];
const FIELDS:[(i32,i32,i32,i32);4]=[(237,481,88,34),(538,481,88,34),(560,525,66,34),(38,628,588,34)];
thread_local!{
 static FONTS:RefCell<Vec<(i32,i32,i32,HFONT)>>=const{RefCell::new(Vec::new())};
 static FIELD_BRUSH:Cell<Option<HBRUSH>>=const{Cell::new(None)};
 static COMBOS:RefCell<HashMap<isize,(Vec<String>,usize)>>=RefCell::new(HashMap::new());

 static CHILDREN:RefCell<Vec<(HWND,(i32,i32,i32,i32))>>=const{RefCell::new(Vec::new())};
 static ORIGIN:Cell<(i32,i32)>=const{Cell::new((0,0))};
}
fn rgb(c:u32)->COLORREF{COLORREF(((c>>16)&255)|(c&0xff00)|((c&255)<<16))}
fn px(n:i32,dpi:i32)->i32{(n*dpi+48)/96}
fn rr(x:i32,y:i32,w:i32,h:i32,d:i32)->RECT{RECT{left:px(x,d),top:px(y,d),right:px(x+w,d),bottom:px(y+h,d)}}
fn translated(r:RECT,x:i32,y:i32)->RECT{RECT{left:r.left+x,top:r.top+y,right:r.right+x,bottom:r.bottom+y}}
fn lerp(a:u32,b:u32,t:f32)->u32{let t=t.clamp(0.,1.);let mut c=0;for shift in [0,8,16]{let x=((a>>shift)&255)as f32;let y=((b>>shift)&255)as f32;c|=((x+(y-x)*t).round()as u32)<<shift;}c}
fn parent_color(y:i32,d:i32)->u32{let y=y as f32*96./d as f32;for (_,cy,_,ch) in CARDS{if y>=cy as f32&&y<(cy+ch)as f32{return lerp(CARD1,CARD2,(y-cy as f32)/ch as f32)}}lerp(BG1,BG2,y/HEIGHT as f32)}
pub fn apply(h:HWND){unsafe{
 let dark=BOOL(1);let _=DwmSetWindowAttribute(h,DWMWA_USE_IMMERSIVE_DARK_MODE,(&dark as *const BOOL).cast(),4);
 let corner=DWMWCP_ROUND;let _=DwmSetWindowAttribute(h,DWMWA_WINDOW_CORNER_PREFERENCE,&corner as *const _ as *const core::ffi::c_void,4);
}}
fn font(d:i32,size:i32,weight:i32)->HFONT{FONTS.with(|fs|{let mut f=fs.borrow_mut();if let Some((_,_,_,h))=f.iter().find(|(di,s,w,_)|*di==d&&*s==size&&*w==weight){return *h}let h=unsafe{CreateFontW(-px(size,d),0,0,0,weight,0,0,0,DEFAULT_CHARSET,OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,CLEARTYPE_QUALITY,DEFAULT_PITCH.0 as u32,w!("Segoe UI"))};f.push((d,size,weight,h));h})}
pub fn child(h:HWND,d:i32,r:(i32,i32,i32,i32)){unsafe{let f=font(d,14,500);SendMessageW(h,WM_SETFONT,Some(WPARAM(f.0 as usize)),Some(LPARAM(1)));}CHILDREN.with(|cs|cs.borrow_mut().push((h,r)));}
pub fn label_font(h:HWND,d:i32,size:i32,weight:i32){unsafe{let f=font(d,size,weight);SendMessageW(h,WM_SETFONT,Some(WPARAM(f.0 as usize)),Some(LPARAM(1)));}}
pub const SWITCH_TIMER:usize=44;
#[derive(Clone,Copy)] struct SwitchAnim{from:f32,to:f32,start:std::time::Instant}
thread_local!{static SWITCHES:RefCell<HashMap<isize,SwitchAnim>>=RefCell::new(HashMap::new());static KNOWN:RefCell<HashMap<isize,bool>>=RefCell::new(HashMap::new());}
fn sample(a:SwitchAnim)->(f32,bool){let t=(a.start.elapsed().as_secs_f32()/0.16).clamp(0.,1.);let ease=t*t*(3.-2.*t);(a.from+(a.to-a.from)*ease,t>=1.)}
pub fn check(h:HWND,on:bool){unsafe{
 let prior=KNOWN.with(|k|k.borrow_mut().insert(h.0 as isize,on));SetWindowLongPtrW(h,GWLP_USERDATA,on as isize);
 if let Some(old)=prior{if old!=on{let to=if on{1.}else{0.};let from=SWITCHES.with(|s|s.borrow().get(&(h.0 as isize)).copied().map(|a|sample(a).0).unwrap_or(if old{1.}else{0.}));SWITCHES.with(|s|s.borrow_mut().insert(h.0 as isize,SwitchAnim{from,to,start:std::time::Instant::now()}));if let Ok(parent)=GetParent(h){SetTimer(Some(parent),SWITCH_TIMER,12,None);}}}
 let _=InvalidateRect(Some(h),None,false);
}}
pub fn finish_switch(h:HWND,on:bool,from:Option<f32>){
 check(h,on);
 if let Some(from)=from{let to=on as u8 as f32;if (from-to).abs()>0.001{SWITCHES.with(|s|s.borrow_mut().insert(h.0 as isize,SwitchAnim{from,to,start:std::time::Instant::now()}));unsafe{if let Ok(p)=GetParent(h){SetTimer(Some(p),SWITCH_TIMER,10,None);}}}else{SWITCHES.with(|s|s.borrow_mut().remove(&(h.0 as isize)));}}
}
pub fn tick(h:HWND){unsafe{let active=SWITCHES.with(|s|{let mut all=s.borrow_mut();all.retain(|key,a|{let _=InvalidateRect(Some(HWND(*key as _)),None,false);!sample(*a).1});!all.is_empty()});let springs=crate::elastic::tick();if !active&&!springs{let _=KillTimer(Some(h),SWITCH_TIMER);}}}
fn draw_switch(dc:HDC,h:HWND,x:i32,y:i32,d:i32,focused:bool){
 let p=crate::elastic::pose(h);
 let t=p.progress.or_else(||SWITCHES.with(|a|a.borrow().get(&(h.0 as isize)).copied()).map(|a|sample(a).0)).unwrap_or(if checked(h){1.}else{0.});
 let sx=d as f32/96.;
 let press=p.stretch;
 let cx=x as f32+20.*sx+p.x*2.0*sx;let cy=y as f32+12.*sx+p.y*1.1*sx;
 let ww=(40.+4.0*press)*sx;let hh=(24.-0.8*press)*sx;
 let r=RECT{left:(cx-ww/2.).round()as i32,top:(cy-hh/2.).round()as i32,right:(cx+ww/2.).round()as i32,bottom:(cy+hh/2.).round()as i32};
 let top=lerp(0x404963,0xb8d0ff,t);let bottom=lerp(0x31394f,0x829fff,t);
 let rim=lerp(0x65718a,0xd7e7ff,t);
 gradient_round(dc,r,r.bottom-r.top,top,bottom,if focused{lerp(rim,0xbfd2fa,0.28)}else{rim});
 // The knob remains attached to the pointer while dragging; a slight liquid
 // elongation and moving highlight are confined to the switch's local bounds.
 let kx=cx+(t-0.5)*(ww-22.*sx);let kw=(19.+3.0*press)*sx;let kh=(19.+0.5*press)*sx;
 let knob=RECT{left:(kx-kw/2.).round()as i32,top:(cy-kh/2.).round()as i32,right:(kx+kw/2.).round()as i32,bottom:(cy+kh/2.).round()as i32};
 let shadow=RECT{top:knob.top+1,bottom:knob.bottom+1,..knob};round(dc,shadow,shadow.bottom-shadow.top,lerp(0x252b3b,0x7489ca,t),lerp(0x252b3b,0x7489ca,t));
 gradient_round(dc,knob,knob.bottom-knob.top,0xffffff,lerp(0xc9d2e8,0xebf1ff,t),0xe4edff);
}
fn elastic_rect(r:RECT,d:i32,h:HWND)->RECT{
 let p=crate::elastic::pose(h);let f=d as f32/96.;let wx=(p.stretch*1.8*f).round()as i32;let wy=(p.stretch*1.3*f).round()as i32;let dx=(p.x*1.35*f).round()as i32;let dy=(p.y*1.25*f).round()as i32;
 RECT{left:r.left-wx+dx,right:r.right+wx+dx,top:r.top-wy+dy,bottom:r.bottom+wy+dy}
}

pub fn checked(h:HWND)->bool{unsafe{GetWindowLongPtrW(h,GWLP_USERDATA)==1}}
pub fn combo(h:HWND,labels:&[&str],on:u8){if let Some(s)=labels.get(on as usize){unsafe{let _=SetWindowTextW(h,&windows::core::HSTRING::from(*s));}}COMBOS.with(|c|c.borrow_mut().insert(h.0 as isize,(labels.iter().map(|s|s.to_string()).collect(),(on as usize).min(labels.len().saturating_sub(1)))));}
pub fn selected(h:HWND)->u8{COMBOS.with(|c|c.borrow().get(&(h.0 as isize)).map(|(_,i)|*i as u8).unwrap_or(0))}
fn combo_value(h:HWND)->Option<String>{COMBOS.with(|c|c.borrow().get(&(h.0 as isize)).and_then(|(l,i)|l.get(*i).cloned()))}
#[derive(Clone)]
struct Popup { hwnd:HWND, target:HWND, labels:Vec<String>, selected:usize, hover:usize, dpi:i32 }
thread_local!{static POP:RefCell<Option<Popup>>=const{RefCell::new(None)};}
const DROP:PCWSTR=w!("DesktopReveal.Dropdown");
pub fn choose(parent:HWND,h:HWND)->bool{
 let Some((labels,index))=COMBOS.with(|c|c.borrow().get(&(h.0 as isize)).cloned()) else{return false};
 if let Some(old)=POP.with(|p|p.borrow().as_ref().map(|p|p.hwnd)){unsafe{let _=DestroyWindow(old);}}
 unsafe{
  let d=GetDpiForWindow(h).max(96)as i32;let mut r=RECT::default();let _=GetWindowRect(h,&mut r);
  r.left+=px(3,d);r.right-=px(3,d);r.bottom-=px(3,d);let width=(r.right-r.left).max(px(170,d));let height=px(12+34*labels.len()as i32,d);
  let mon=MonitorFromWindow(parent,MONITOR_DEFAULTTONEAREST);let mut mi=MONITORINFO{cbSize:size_of::<MONITORINFO>()as u32,..Default::default()};let _=GetMonitorInfoW(mon,&mut mi);
  let x=r.left.min(mi.rcWork.right-width);let y=if r.bottom+px(5,d)+height<=mi.rcWork.bottom{r.bottom+px(5,d)}else{(r.top-px(5,d)-height).max(mi.rcWork.top)};
  let Ok(hi)=windows::Win32::System::LibraryLoader::GetModuleHandleW(None)else{return true};
  let cls=WNDCLASSW{lpfnWndProc:Some(drop_wnd),hInstance:hi.into(),lpszClassName:DROP,hCursor:LoadCursorW(None,IDC_ARROW).unwrap_or_default(),..Default::default()};
  let _=RegisterClassW(&cls);
  let Ok(hwnd)=CreateWindowExW(WS_EX_TOOLWINDOW,DROP,w!("Выбор"),WS_POPUP,x,y,width,height,Some(parent),None,Some(hi.into()),None)else{return true};
  POP.with(|p|*p.borrow_mut()=Some(Popup{hwnd,target:h,labels,selected:index,hover:index,dpi:d}));
  let reg=CreateRoundRectRgn(0,0,width+1,height+1,px(22,d),px(22,d));if SetWindowRgn(hwnd,Some(reg),true)==0{let _=DeleteObject(reg.into());}
  let _=ShowWindow(hwnd,SW_SHOW);let _=SetForegroundWindow(hwnd);let _=SetFocus(Some(hwnd));let _=InvalidateRect(Some(hwnd),None,true);
 }true
}
fn choose_index(p:&Popup,i:usize){if i<p.labels.len(){COMBOS.with(|c|if let Some((_,n))=c.borrow_mut().get_mut(&(p.target.0 as isize)){*n=i});unsafe{let _=SetWindowTextW(p.target,&windows::core::HSTRING::from(&p.labels[i]));let _=InvalidateRect(Some(p.target),None,false);}}}
unsafe extern "system" fn drop_wnd(h:HWND,m:u32,w:WPARAM,l:LPARAM)->LRESULT{
 let state=POP.with(|p|p.borrow().as_ref().filter(|p|p.hwnd==h).cloned());
 let Some(p)=state else{return unsafe{DefWindowProcW(h,m,w,l)}};
 match m{
 WM_PAINT=>{unsafe{let mut ps=PAINTSTRUCT::default();let dc=BeginPaint(h,&mut ps);let mut r=RECT::default();let _=GetClientRect(h,&mut r);
 fill(dc,r,0x151b33);gradient_round(dc,r,px(22,p.dpi),0x202841,0x11172e,0x515e86);
 for(i,s)in p.labels.iter().enumerate(){let row=RECT{left:px(6,p.dpi),top:px(6+i as i32*34,p.dpi),right:r.right-px(6,p.dpi),bottom:px(40+i as i32*34,p.dpi)};if i==p.hover{round(dc,row,px(14,p.dpi),0x35446b,0x3f507b);}else if i==p.selected{round(dc,row,px(14,p.dpi),0x26324e,0x303d5c);}
 let mut q=row;q.left+=px(10,p.dpi);q.right-=px(17,p.dpi);draw_text(dc,q,s,TEXT,false,p.dpi,14,500);
 if i==p.selected{let dot=RECT{left:row.right-px(13,p.dpi),top:(row.top+row.bottom-px(5,p.dpi))/2,right:row.right-px(8,p.dpi),bottom:(row.top+row.bottom+px(5,p.dpi))/2};round(dc,dot,px(5,p.dpi),0xb8d0ff,0xb8d0ff);}
 }let _=EndPaint(h,&ps);}LRESULT(0)}
 WM_ERASEBKGND=>LRESULT(1),
 WM_MOUSEMOVE=>{let y=((l.0>>16)&0xffff)as i16 as i32;let i=((y-px(6,p.dpi))/px(34,p.dpi)).clamp(0,p.labels.len()as i32-1)as usize;if y>=px(6,p.dpi)&&i!=p.hover{POP.with(|a|if let Some(p)=a.borrow_mut().as_mut(){p.hover=i});unsafe{let _=InvalidateRect(Some(h),None,false);}}LRESULT(0)}
 WM_LBUTTONUP=>{let y=((l.0>>16)&0xffff)as i16 as i32;if y>=px(6,p.dpi){let i=((y-px(6,p.dpi))/px(34,p.dpi))as usize;choose_index(&p,i);}unsafe{let _=DestroyWindow(h);let _=SetFocus(Some(p.target));}LRESULT(0)}
 WM_KEYDOWN=>{match w.0 as u32{0x1b=>{unsafe{let _=DestroyWindow(h);let _=SetFocus(Some(p.target));}},0x0d|0x20=>{choose_index(&p,p.hover);unsafe{let _=DestroyWindow(h);let _=SetFocus(Some(p.target));}},0x26|0x28|0x24|0x23=>{let i=match w.0 as u32{0x26=>p.hover.saturating_sub(1),0x28=>(p.hover+1).min(p.labels.len()-1),0x24=>0,_=>p.labels.len()-1};POP.with(|a|if let Some(p)=a.borrow_mut().as_mut(){p.hover=i});unsafe{let _=InvalidateRect(Some(h),None,false);}},_=>{}}LRESULT(0)}
 WM_ACTIVATE if w.0&0xffff==0=>{unsafe{let _=DestroyWindow(h);}LRESULT(0)}
 WM_NCDESTROY=>{POP.with(|a|{a.borrow_mut().take();});unsafe{DefWindowProcW(h,m,w,l)}}
 _=>unsafe{DefWindowProcW(h,m,w,l)}
 }
}
pub fn measure(_d:&mut MEASUREITEMSTRUCT,_dpi:i32)->bool{false}

fn fill(h:HDC,r:RECT,c:u32){unsafe{let b=CreateSolidBrush(rgb(c));FillRect(h,&r,b);let _=DeleteObject(b.into());}}
fn blended(h:HDC,x:i32,y:i32,w:i32,hh:i32,sw:i32,sh:i32,data:&[u8]){unsafe{
 if w<=0||hh<=0||sw<=0||sh<=0||data.len()!=(sw*sh*4)as usize{return}
 let mut bi=BITMAPINFO::default();bi.bmiHeader=BITMAPINFOHEADER{biSize:size_of::<BITMAPINFOHEADER>()as u32,biWidth:sw,biHeight:-sh,biPlanes:1,biBitCount:32,biCompression:BI_RGB.0,..Default::default()};
 let mut bits=std::ptr::null_mut();let Ok(bm)=CreateDIBSection(Some(h),&bi,DIB_RGB_COLORS,&mut bits,None,0)else{return};if bits.is_null(){let _=DeleteObject(bm.into());return}
 std::ptr::copy_nonoverlapping(data.as_ptr(),bits.cast(),data.len());let dc=CreateCompatibleDC(Some(h));let old=SelectObject(dc,bm.into());
 let _=AlphaBlend(h,x,y,w,hh,dc,0,0,sw,sh,BLENDFUNCTION{BlendOp:AC_SRC_OVER as u8,BlendFlags:0,SourceConstantAlpha:255,AlphaFormat:AC_SRC_ALPHA as u8});
 SelectObject(dc,old);let _=DeleteDC(dc);let _=DeleteObject(bm.into());
}}
fn pixel(buf:&mut[u8],i:usize,c:u32,alpha:f32){let a=alpha.clamp(0.,1.);buf[i]=((c&255)as f32*a).round()as u8;buf[i+1]=(((c>>8)&255)as f32*a).round()as u8;buf[i+2]=(((c>>16)&255)as f32*a).round()as u8;buf[i+3]=(a*255.).round()as u8;}
fn sdf(x:f32,y:f32,w:f32,h:f32,r:f32)->f32{let qx=(x-w/2.).abs()-w/2.+r;let qy=(y-h/2.).abs()-h/2.+r;(qx.max(0.).powi(2)+qy.max(0.).powi(2)).sqrt()+qx.max(qy).min(0.)-r}
fn gradient_round(h:HDC,r:RECT,rad:i32,a:u32,b:u32,stroke:u32){
 let w=r.right-r.left;let hh=r.bottom-r.top;if w<=0||hh<=0{return}let radius=(rad as f32/2.).min(w.min(hh)as f32/2.);
 let mut data=vec![0u8;(w*hh*4)as usize];
 for y in 0..hh {let c=lerp(a,b,y as f32/(hh.max(2)-1)as f32);for x in 0..w{let dx=sdf(x as f32+0.5,y as f32+0.5,w as f32,hh as f32,radius);let alpha=(0.5-dx).clamp(0.,1.);let fill=(0.5-(dx+1.)).clamp(0.,1.);let c=lerp(stroke,c,if alpha>0.{fill/alpha}else{0.});pixel(&mut data,((y*w+x)*4)as usize,c,alpha);}}
 blended(h,r.left,r.top,w,hh,w,hh,&data);
}
fn round(h:HDC,r:RECT,rad:i32,c:u32,line:u32){gradient_round(h,r,rad,c,c,line)}

fn gradient(h:HDC,r:RECT,a:u32,b:u32){unsafe{fn vertex(x:i32,y:i32,c:u32)->TRIVERTEX{TRIVERTEX{x,y,Red:(((c>>16)&255)<<8)as u16,Green:(((c>>8)&255)<<8)as u16,Blue:((c&255)<<8)as u16,Alpha:0}}let vs=[vertex(r.left,r.top,a),vertex(r.right,r.bottom,b)];let m=GRADIENT_RECT{UpperLeft:0,LowerRight:1};let _=GradientFill(h,&vs,(&m as *const GRADIENT_RECT).cast(),1,GRADIENT_FILL_RECT_V);}}
fn draw_text(h:HDC,mut r:RECT,s:&str,c:u32,center:bool,d:i32,size:i32,weight:i32){unsafe{let old=SelectObject(h,font(d,size,weight).into());SetBkMode(h,TRANSPARENT);SetTextColor(h,rgb(c));let mut t=s.encode_utf16().collect::<Vec<_>>();let _=DrawTextW(h,&mut t,&mut r,DT_SINGLELINE|DT_VCENTER|DT_END_ELLIPSIS|DT_NOPREFIX|if center{DT_CENTER}else{DT_LEFT});SelectObject(h,old);}}
fn asset(h:HDC,x:i32,y:i32,w:i32,hh:i32,d:i32,data:&[u8]){
 let sw=w*3;let sh=hh*3;let dw=px(w,d);let dh=px(hh,d);
 if data.len()!=(sw*sh*4)as usize||dw<=0||dh<=0{return}
 // Area averaging in premultiplied BGRA, not GDI's nearest-neighbour scaling.
 let mut out=vec![0u8;(dw*dh*4)as usize];
 for y in 0..dh{for x in 0..dw{
 let x0=x*sw/dw;let x1=((x+1)*sw/dw).max(x0+1).min(sw);let y0=y*sh/dh;let y1=((y+1)*sh/dh).max(y0+1).min(sh);
 let count=((x1-x0)*(y1-y0))as u32;let mut sum=[0u32;4];for yy in y0..y1{for xx in x0..x1{let i=((yy*sw+xx)*4)as usize;for c in 0..4{sum[c]+=data[i+c]as u32;}}}
 let i=((y*dw+x)*4)as usize;for c in 0..4{out[i+c]=((sum[c]+count/2)/count)as u8;}
 }}
 blended(h,x,y,dw,dh,dw,dh,&out);
}
macro_rules! svg{($dc:expr,$x:expr,$y:expr,$w:expr,$h:expr,$d:expr,$n:literal)=>{asset($dc,$x,$y,$w,$h,$d,include_bytes!(concat!("../assets/",$n,".bgra")))}}
pub fn layout(h:HWND){unsafe{let d=GetDpiForWindow(h).max(96)as i32;let mut r=RECT::default();let _=GetClientRect(h,&mut r);let x=((r.right-px(WIDTH,d))/2).max(0);let y=((r.bottom-px(HEIGHT,d))/2).max(0);ORIGIN.set((x,y));
 CHILDREN.with(|cs|for(h,(a,b,c,e))in cs.borrow().iter(){let _=MoveWindow(*h,x+px(*a,d),y+px(*b,d),px(*c,d),px(*e,d),true);});
 let rad=if IsZoomed(h).as_bool(){0}else{px(60,d)};let rg=CreateRoundRectRgn(0,0,r.right+1,r.bottom+1,rad,rad);if SetWindowRgn(h,Some(rg),true)==0{let _=DeleteObject(rg.into());}let _=InvalidateRect(Some(h),None,true);}}
pub fn drag_hit(h:HWND,lp:LPARAM)->bool{unsafe{let mut point=POINT{x:(lp.0&0xffff)as i16 as i32,y:((lp.0>>16)&0xffff)as i16 as i32};let _=ScreenToClient(h,&mut point);let d=GetDpiForWindow(h).max(96)as i32;let(x,y)=ORIGIN.get();point.y<y+px(52,d)&&point.x<x+px(535,d)}}
pub fn paint(h:HWND){unsafe{
 let d=GetDpiForWindow(h).max(96)as i32;let mut ps=PAINTSTRUCT::default();let dc=BeginPaint(h,&mut ps);let mut client=RECT::default();let _=GetClientRect(h,&mut client);let mem=CreateCompatibleDC(Some(dc));let bm=CreateCompatibleBitmap(dc,client.right.max(1),client.bottom.max(1));let old=SelectObject(mem,bm.into());
 gradient(mem,client,BG1,BG2);
 let(x,y)=ORIGIN.get();let rect=|a,b,c,e|translated(rr(a,b,c,e,d),x,y);
 let region=CreateRoundRectRgn(0,0,client.right,client.bottom,px(60,d),px(60,d));let edge=CreateSolidBrush(rgb(0x697190));let _=FrameRgn(mem,region,edge,1,1);let _=DeleteObject(edge.into());let _=DeleteObject(region.into());
 for (a,b,c,e) in CARDS{gradient_round(mem,rect(a,b,c,e),px(36,d),CARD1,CARD2,BORDER);}
 for (a,b,c,e) in FIELDS{round(mem,rect(a,b,c,e),px(18,d),FIELD,0x414b70);}
 for by in [189,470]{fill(mem,rect(38,by,588,1),0x343b55);}
 draw_text(mem,rect(24,22,510,24),"DesktopReveal — настройки",MUTED,false,d,12,500);
 gradient_round(mem,rect(24,57,44,44),px(26,d),0xdbe7ff,0x7067d4,0xaab8f0);
 svg!(mem,x+px(34,d),y+px(67,d),24,24,d,"app");
 draw_text(mem,rect(80,57,490,44),"DesktopReveal",0xfafbff,false,d,29,700);
 round(mem,rect(596,65,44,27),px(27,d),0x26304b,0x4c587e);
 draw_text(mem,rect(596,65,44,27),"0.1.4",0xdfe8ff,true,d,12,600);
 draw_text(mem,rect(38,126,588,20),"ОСНОВНЫЕ",0xc9d8ff,false,d,11,700);
 draw_text(mem,rect(38,350,588,20),"АНИМАЦИЯ",0xc9d8ff,false,d,11,700);
 svg!(mem,x+px(24,d),y+px(722,d),7,7,d,"status");
 let _=BitBlt(dc,0,0,client.right,client.bottom,Some(mem),0,0,SRCCOPY);SelectObject(mem,old);let _=DeleteObject(bm.into());let _=DeleteDC(mem);let _=EndPaint(h,&ps);
}}
pub fn colors(h:HDC,editable:bool)->LRESULT{unsafe{SetTextColor(h,rgb(TEXT));if editable{SetBkMode(h,OPAQUE);SetBkColor(h,rgb(FIELD));let brush=FIELD_BRUSH.with(|b|if let Some(h)=b.get(){h}else{let h=CreateSolidBrush(rgb(FIELD));b.set(Some(h));h});LRESULT(brush.0 as isize)}else{SetBkMode(h,TRANSPARENT);LRESULT(GetStockObject(NULL_BRUSH).0 as isize)}}}
fn child_background(dc:HDC,r:RECT,h:HWND,d:i32){unsafe{let mut p=[POINT{x:0,y:0}];let parent=GetParent(h).ok();let _=MapWindowPoints(Some(h),parent,&mut p);let(_,oy)=ORIGIN.get();gradient(dc,r,parent_color(p[0].y-oy,d),parent_color(p[0].y-oy+r.bottom,d));}}
fn title(h:HWND)->String{crate::text(h)}
pub fn draw(v:&DRAWITEMSTRUCT)->bool{
 let dc=v.hDC;let full=v.rcItem;

 if v.CtlType!=ODT_BUTTON{return false}
 let h=v.hwndItem;let d=unsafe{GetDpiForWindow(h)}.max(96)as i32;let focused=v.itemState.0&ODS_FOCUS.0!=0;let pressed=v.itemState.0&ODS_SELECTED.0!=0||crate::elastic::pose(h).held;
 child_background(dc,full,h,d);let pad=px(3,d);let r=if v.CtlID==0{RECT{left:full.left,top:full.top+pad,right:full.right-2*pad,bottom:full.bottom-pad}}else{elastic_rect(RECT{left:full.left+pad,top:full.top+pad,right:full.right-pad,bottom:full.bottom-pad},d,h)};
 if let Some(s)=combo_value(h){round(dc,r,px(18,d),if pressed{0x1e2949}else{FIELD},if focused{0x7899de}else{0x414b70});let mut q=r;q.left+=px(11,d);q.right-=px(27,d);draw_text(dc,q,&s,TEXT,false,d,14,500);svg!(dc,r.right-px(26,d),(r.bottom+r.top-px(14,d))/2,14,14,d,"chevron");return true}
 if v.CtlID as usize==MIN||v.CtlID as usize==MAX||v.CtlID as usize==CLOSE{round(dc,r,px(14,d),if pressed{0x374366}else{0x1c233b},0x1c233b);let x=(r.left+r.right-px(16,d))/2;let y=(r.top+r.bottom-px(16,d))/2;match v.CtlID as usize{MIN=>svg!(dc,x,y,16,16,d,"minimize"),MAX=>svg!(dc,x,y,16,16,d,"maximize"),_=>svg!(dc,x,y,16,16,d,"close")};return true}
 if v.CtlID==0 {
 let label=title(h);let mut q=r;q.right-=px(48,d);if label.starts_with("Горячая клавиша"){draw_text(dc,q,"Горячая клавиша",TEXT,false,d,14,500);let mut x=px(128,d);for (key,ww) in [("Ctrl",33),("Alt",30),("D",22)]{let key_r=RECT{left:x,top:(r.top+r.bottom-px(21,d))/2,right:x+px(ww,d),bottom:(r.top+r.bottom+px(21,d))/2};round(dc,key_r,px(10,d),0x2a3450,0x485576);draw_text(dc,key_r,key,0xe2ebff,true,d,11,600);x+=px(ww+4,d);if key!="D"{let plus=RECT{left:x,top:r.top,right:x+px(8,d),bottom:r.bottom};draw_text(dc,plus,"+",MUTED,true,d,11,500);x+=px(12,d);}}}else{draw_text(dc,q,&label,TEXT,false,d,14,500);}
 let x=r.right-px(40,d);let y=(r.top+r.bottom-px(24,d))/2;draw_switch(dc,h,x,y,d,focused);
 }else{
 let primary=v.CtlID as usize==crate::APPLY;let(a,b,line)=if primary{(if pressed{0xe0edff}else{ACCENT},0xafbeff,0xdce9ff)}else{(if pressed{0x465274}else{0x262b44},0x191b32,0x4e5878)};
 gradient_round(dc,r,px(26,d),a,b,if focused{0x9cbaff}else{line});draw_text(dc,r,&title(h),if primary{INK}else{TEXT},true,d,14,600);
 }true
}

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod config;
mod input;
mod motion;
mod theme;
mod elastic;
mod native;
mod win;
mod snapshot;
use config::Config;
use motion::DesktopMotion;
use smooth_platform::util::id;
use std::{cell::RefCell, time::Instant};
use windows::core::{w,HSTRING,PCWSTR,Result};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{Com::*, Console::*, Diagnostics::ToolHelp::*, LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
    UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

const CLASS:PCWSTR=w!("DesktopReveal.Settings");
const SHOW:u32=WM_APP+80;
const QUIT:u32=WM_APP+81;
const TRAY:u32=WM_APP+82;
const TIMER:usize=1;
const HOTKEY:i32=1;
const APPLY:usize=101; const TEST:usize=102; const EXIT:usize=103; const HIDE:usize=104;
thread_local!{static APP:RefCell<Option<App>>=const{RefCell::new(None)};}

fn scale(n:i32,dpi:i32)->i32 {(n*dpi+48)/96}
fn set_text(h:HWND,s:&str){unsafe{let _=SetWindowTextW(h,&HSTRING::from(s));}}
fn text(h:HWND)->String{unsafe{let n=GetWindowTextLengthW(h).clamp(0,4096);let mut b=vec![0u16;n as usize+1];let n=GetWindowTextW(h,&mut b).max(0) as usize;String::from_utf16_lossy(&b[..n])}}

fn set_check(h:HWND,on:bool){theme::check(h,on);}
fn checked(h:HWND)->bool{theme::checked(h)}
fn choice(h:HWND)->u8{theme::selected(h)}
fn child(parent:HWND,class:PCWSTR,title:&str,flags:WINDOW_STYLE,ex:WINDOW_EX_STYLE,id:usize,r:(i32,i32,i32,i32),dpi:i32)->Result<HWND>{unsafe{
    let hi=GetModuleHandleW(None)?;
    let h=CreateWindowExW(ex,class,&HSTRING::from(title),WS_CHILD|WS_VISIBLE|flags,scale(r.0,dpi),scale(r.1,dpi),scale(r.2,dpi),scale(r.3,dpi),Some(parent),Some(HMENU(id as *mut _)),Some(hi.into()),None)?;
    theme::child(h,dpi,r); Ok(h)
}}
fn label(p:HWND,title:&str,r:(i32,i32,i32,i32),dpi:i32)->Result<HWND>{child(p,w!("STATIC"),title,WINDOW_STYLE(0x200),WINDOW_EX_STYLE(0),0,r,dpi)}
fn check(p:HWND,title:&str,checked_:bool,r:(i32,i32,i32,i32),dpi:i32)->Result<HWND>{let r=(r.0,r.1-3,r.2+6,r.3+6);let h=child(p,w!("BUTTON"),title,WS_TABSTOP|WINDOW_STYLE(BS_OWNERDRAW as u32),WINDOW_EX_STYLE(0),0,r,dpi)?;set_check(h,checked_);elastic::attach(h,true);Ok(h)}
fn combo(p:HWND,labels:&[&str],on:u8,r:(i32,i32,i32,i32),dpi:i32)->Result<HWND>{let h=button(p,"",301,r,dpi)?;theme::combo(h,labels,on);Ok(h)}
fn edit(p:HWND,s:&str,r:(i32,i32,i32,i32),dpi:i32)->Result<HWND>{child(p,w!("EDIT"),s,WS_TABSTOP|WINDOW_STYLE(ES_AUTOHSCROLL as u32),WINDOW_EX_STYLE(0),0,r,dpi)}
fn button(p:HWND,s:&str,id:usize,r:(i32,i32,i32,i32),dpi:i32)->Result<HWND>{let r=(r.0-3,r.1-3,r.2+6,r.3+6);let h=child(p,w!("BUTTON"),s,WS_TABSTOP|WINDOW_STYLE(BS_OWNERDRAW as u32),WINDOW_EX_STYLE(0),id,r,dpi)?;elastic::attach(h,false);Ok(h)}

struct Ui {
    enabled:HWND, startup:HWND, trigger:HWND, primary:HWND, hotkey:HWND,
    animation:HWND, respect:HWND, suppress:HWND, duration:HWND, direction:HWND, margin:HWND, limit:HWND,
    excluded:HWND, status:HWND,
}
impl Ui {
    fn new(h:HWND,c:&Config)->Result<Self>{
        let dpi=unsafe{GetDpiForWindow(h)}.max(96) as i32;
        button(h,"Свернуть",theme::MIN,(538,21,26,24),dpi)?;
        button(h,"Развернуть",theme::MAX,(576,21,26,24),dpi)?;
        button(h,"Закрыть",theme::CLOSE,(614,21,26,24),dpi)?;
        let enabled=check(h,"Включить твик",c.enabled,(38,154,287,25),dpi)?;
        let startup=check(h,"Автозапуск",config::autostart(),(339,154,287,25),dpi)?;
        label(h,"Способ вызова",(38,200,280,34),dpi)?;
        let trigger=combo(h,&["Обычный клик","Ctrl + клик","Только горячая клавиша"],c.trigger,(334,200,292,34),dpi)?;
        label(h,"Какие окна сворачивать",(38,244,280,34),dpi)?;
        let primary=combo(h,&["Все мониторы","Только основной монитор"],c.primary as u8,(334,244,292,34),dpi)?;
        let hotkey=check(h,"Горячая клавиша Ctrl + Alt + D",c.hotkey,(38,286,588,25),dpi)?;
        let animation=check(h,"Сдвиг к краям",c.animation,(38,378,287,25),dpi)?;
        let respect=check(h,"Эффекты Windows",c.respect_system,(339,378,287,25),dpi)?;
        let suppress=check(h,"Убирать двойную анимацию",c.suppress_native,(38,413,588,25),dpi)?;
        theme::label_font(label(h,"Временно отключает сворачивание Windows и возвращает его.",(38,442,588,20),dpi)?,dpi,13,400);
        label(h,"Длительность, мс",(38,481,190,34),dpi)?;
        let duration=edit(h,&c.duration_ms.to_string(),(248,489,66,21),dpi)?;
        label(h,"Отступ, px",(339,481,185,34),dpi)?;
        let margin=edit(h,&c.margin.to_string(),(549,489,66,21),dpi)?;
        label(h,"Направление",(38,525,205,34),dpi)?;
        let direction=combo(h,&["Ближайший край","Влево","Вправо","Вверх","Вниз"],c.direction,(253,525,169,34),dpi)?;
        label(h,"Лимит окон",(435,525,118,34),dpi)?;
        let limit=edit(h,&c.max_windows.to_string(),(571,533,44,21),dpi)?;
        theme::label_font(label(h,"Исключения по имени процесса (через ;)",(38,600,588,25),dpi)?,dpi,14,600);
        let excluded=edit(h,&c.excluded,(49,636,566,21),dpi)?;
        theme::label_font(label(h,"Игровые полноэкранные режимы всегда защищены.",(38,670,588,20),dpi)?,dpi,13,400);
        let status=label(h,if c.enabled{"Твик включён."}else{"Твик выключен."},(39,712,585,27),dpi)?;
        theme::label_font(status,dpi,13,500);
        button(h,"Применить",APPLY,(24,746,148,40),dpi)?;
        button(h,"Проверить",TEST,(180,746,148,40),dpi)?;
        button(h,"В трей",HIDE,(336,746,148,40),dpi)?;
        button(h,"Выйти",EXIT,(492,746,148,40),dpi)?;
        theme::layout(h);
        Ok(Self{enabled,startup,trigger,primary,hotkey,animation,respect,suppress,duration,direction,margin,limit,excluded,status})
    }

    fn read(&self)->Config{
        let mut c=Config{enabled:checked(self.enabled),trigger:choice(self.trigger),primary:choice(self.primary)==1,hotkey:checked(self.hotkey),
            animation:checked(self.animation),respect_system:checked(self.respect),suppress_native:checked(self.suppress),duration_ms:text(self.duration).parse().unwrap_or(300),
            direction:choice(self.direction),margin:text(self.margin).parse().unwrap_or(8),max_windows:text(self.limit).parse().unwrap_or(24),excluded:text(self.excluded)};
        c.repair(); c
    }
    fn values(&self,c:&Config){set_check(self.suppress,c.suppress_native);set_text(self.duration,&c.duration_ms.to_string());set_text(self.margin,&c.margin.to_string());set_text(self.limit,&c.max_windows.to_string());set_text(self.excluded,&c.excluded);set_check(self.hotkey,c.hotkey);}
    fn status(&self,s:&str){set_text(self.status,s);unsafe{if let Ok(parent)=GetParent(self.status){let _=InvalidateRect(Some(parent),None,false);}}}
    fn is_check(&self,h:HWND)->bool{[self.enabled,self.startup,self.hotkey,self.animation,self.respect,self.suppress].contains(&h)}
}

fn blocked(c:&Config)->bool{
    use smooth_platform::wins;
    if wins::game_running() || wins::fullscreen(wins::foreground()).is_some(){return true;}
    // Only consult the process list on a user invocation or during an active
    // transition. The tweak never attaches to, changes or terminates a process.
    let names:Vec<_>=c.excluded.split(';').map(|s|s.trim().to_ascii_lowercase()).filter(|s|!s.is_empty()).collect();
    if names.is_empty(){return false;}
    unsafe {
        let Ok(snap)=CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0) else{return true;};
        let mut pe=PROCESSENTRY32W{dwSize:size_of::<PROCESSENTRY32W>() as u32,..Default::default()};
        let mut p=Process32FirstW(snap,&mut pe).is_ok(); let mut found=false;
        while p {
            let end=pe.szExeFile.iter().position(|v|*v==0).unwrap_or(pe.szExeFile.len());
            let name=String::from_utf16_lossy(&pe.szExeFile[..end]).to_ascii_lowercase();
            if names.contains(&name){found=true;break;}
            p=Process32NextW(snap,&mut pe).is_ok();
        }
        let _=CloseHandle(snap);found
    }
}

struct App { hwnd:HWND, ui:Ui, cfg:Config, motion:DesktopMotion, listening:bool, hotkey:bool, tray:bool, taskbar_msg:u32 }
impl App {
    fn new(hwnd:HWND)->Result<Self>{
        theme::apply(hwnd);
        let cfg=Config::load();let ui=Ui::new(hwnd,&cfg)?;
        let mut a=Self{hwnd,ui,cfg,motion:Default::default(),listening:false,hotkey:false,tray:false,taskbar_msg:unsafe{RegisterWindowMessageW(w!("TaskbarCreated"))}};
        a.register_inputs(); a.add_tray(); Ok(a)
    }
    fn add_tray(&mut self){
        unsafe{
            let Ok(hi)=GetModuleHandleW(None)else{return;};let Ok(icon)=LoadIconW(Some(hi.into()),PCWSTR(101 as *const u16)).or_else(|_|LoadIconW(None,IDI_APPLICATION))else{return;};
            let mut n=NOTIFYICONDATAW{cbSize:size_of::<NOTIFYICONDATAW>() as u32,hWnd:self.hwnd,uID:1,uFlags:NIF_ICON|NIF_TIP|NIF_MESSAGE,uCallbackMessage:TRAY,hIcon:icon,..Default::default()};
            for (to,from) in n.szTip.iter_mut().zip("DesktopReveal — настройки".encode_utf16()){*to=from;}
            self.tray=Shell_NotifyIconW(NIM_ADD,&n).as_bool();
        }
    }
    fn register_inputs(&mut self){
        let mouse=self.cfg.enabled && self.cfg.trigger!=2;
        if mouse!=self.listening {
            match input::listen(id(self.hwnd),mouse) {Ok(())=>self.listening=mouse,Err(_)=>self.ui.status("Не удалось изменить обработку мыши.")}
        }
        let hot=self.cfg.enabled&&self.cfg.hotkey;
        if hot!=self.hotkey {
            if hot {
                if unsafe{RegisterHotKey(Some(self.hwnd),HOTKEY,MOD_CONTROL|MOD_ALT|MOD_NOREPEAT,b'D' as u32)}.is_ok(){self.hotkey=true;}
                else {self.cfg.hotkey=false;set_check(self.ui.hotkey,false);self.ui.status("Ctrl+Alt+D уже занято. Выбери клик.")}
            } else {unsafe{let _=UnregisterHotKey(Some(self.hwnd),HOTKEY);}self.hotkey=false;}
        }
    }
    fn apply(&mut self)->bool{
        let new=self.ui.read();
        if checked(self.ui.startup)!=config::autostart(){
            if config::set_autostart(checked(self.ui.startup)).is_err(){
                set_check(self.ui.startup,config::autostart());self.ui.status("Не удалось изменить автозапуск.");return false;
            }
        }
        let requested_hotkey=new.enabled&&new.hotkey;
        self.cfg=new;
        self.motion.cancel();
        self.register_inputs();
        self.ui.values(&self.cfg);
        if self.cfg.save().is_err(){self.ui.status("Не удалось сохранить конфигурацию.");return false;}
        self.ui.status(if self.cfg.enabled&&self.cfg.trigger!=2&&!self.listening {"Клик не зарегистрирован. Попробуйте отключить и включить."} else if requested_hotkey&&!self.hotkey {"Ctrl+Alt+D занято. Остальные настройки сохранены."} else if self.cfg.enabled {"Настройки сохранены. Твик включён."} else {"Настройки сохранены. Твик выключен."});
        true
    }
    fn show(&self){unsafe{let _=ShowWindow(self.hwnd,SW_RESTORE);let _=SetForegroundWindow(self.hwnd);}}
    fn hide(&self){if self.tray{unsafe{let _=ShowWindow(self.hwnd,SW_HIDE);}}else{unsafe{let _=DestroyWindow(self.hwnd);}}}
    fn schedule(&mut self){
        unsafe{let _=KillTimer(Some(self.hwnd),TIMER);}
        if !self.motion.active(){return;}
        let safe=self.cfg.enabled&&!blocked(&self.cfg);
        if let Some(deadline)=self.motion.tick(Instant::now(),safe){
            let ms=deadline.saturating_duration_since(Instant::now()).as_millis().clamp(1,1500) as u32;
            unsafe{SetTimer(Some(self.hwnd),TIMER,ms,None);}
        }
    }
    fn toggle(&mut self){
        if !self.cfg.enabled {self.ui.status("Твик выключен.");return;}
        if blocked(&self.cfg){self.ui.status("Твик приостановлен: игра, полный экран или исключение.");return;}
        self.motion.toggle(&self.cfg);
        self.schedule();
    }
}
impl Drop for App {fn drop(&mut self){
    self.motion.cancel();
    if self.listening{let _=input::listen(id(self.hwnd),false);}
    unsafe{if self.hotkey{let _=UnregisterHotKey(Some(self.hwnd),HOTKEY);}
        if self.tray{let n=NOTIFYICONDATAW{cbSize:size_of::<NOTIFYICONDATAW>() as u32,hWnd:self.hwnd,uID:1,..Default::default()};let _=Shell_NotifyIconW(NIM_DELETE,&n);}
    }
}}

unsafe extern "system" fn wnd(h:HWND,m:u32,w:WPARAM,l:LPARAM)->LRESULT{
    match m {
        WM_TIMER if w.0==theme::SWITCH_TIMER=>{theme::tick(h);return LRESULT(0);}
        WM_SIZE=>{theme::layout(h);return LRESULT(0);}
        WM_NCHITTEST if theme::drag_hit(h,l)=>return LRESULT(HTCAPTION as isize),
        WM_PAINT=>{theme::paint(h);return LRESULT(0);}
        WM_ERASEBKGND=>return LRESULT(1),
        WM_CTLCOLORSTATIC=>return theme::colors(HDC(w.0 as _),false),
        WM_CTLCOLOREDIT|WM_CTLCOLORLISTBOX=>return theme::colors(HDC(w.0 as _),true),
        WM_DRAWITEM if l.0!=0=>{if theme::draw(unsafe{&*(l.0 as *const DRAWITEMSTRUCT)}){return LRESULT(1);}}
        WM_MEASUREITEM if l.0!=0=>{let d=unsafe{&mut *(l.0 as *mut MEASUREITEMSTRUCT)};if theme::measure(d,unsafe{GetDpiForWindow(h)}.max(96)as i32){return LRESULT(1);}}
        WM_DESTROY=>{unsafe{PostQuitMessage(0)};return LRESULT(0);}
        _=>{}
    }
    let handled=APP.with(|a|{
        let Ok(mut a)=a.try_borrow_mut() else {return false;};
        let Some(a)=a.as_mut() else{return false;};
        if m==a.taskbar_msg && m!=0 {a.add_tray();return true;}
        match m{
            WM_INPUT=>{if a.cfg.enabled&&a.cfg.trigger!=2{input::raw(id(h),l,a.cfg.trigger==1);}false}
            input::CLICK=>{if a.cfg.trigger!=2{a.toggle();}true}
            WM_HOTKEY if w.0==HOTKEY as usize=>{if a.cfg.hotkey{a.toggle();}true}
            WM_TIMER if w.0==TIMER=>{a.schedule();true}
            SHOW=>{a.show();true}
            QUIT=>{unsafe{let _=DestroyWindow(h);}true}
            TRAY=>{if l.0 as u32==WM_LBUTTONUP || l.0 as u32==WM_RBUTTONUP{a.show();}true}
            WM_CLOSE=>{a.hide();true}
            WM_COMMAND=>{match w.0&0xffff{
                APPLY=>{a.apply();}
                TEST=>{if a.apply(){if a.tray{a.hide();}a.toggle();}}
                HIDE=>a.hide(),
                EXIT=>{unsafe{let _=DestroyWindow(h);}}
                theme::MIN=>{unsafe{let _=ShowWindow(h,SW_MINIMIZE);}},
                theme::MAX=>{unsafe{let _=ShowWindow(h,if IsZoomed(h).as_bool(){SW_RESTORE}else{SW_MAXIMIZE});}},
                theme::CLOSE=>a.hide(),
                _=>{let child=HWND(l.0 as _);if a.ui.is_check(child){set_check(child,!checked(child));}else if !theme::choose(h,child){return false;}},
            }true}
            _=>false,
        }
    });
    if handled{LRESULT(0)}else{unsafe{DefWindowProcW(h,m,w,l)}}
}

fn run(background:bool)->Result<()> {unsafe{
    let mutex=CreateMutexW(None,false,w!("Local\\DesktopReveal.Singleton"))?;
    if GetLastError()==ERROR_ALREADY_EXISTS {
        if let Ok(h)=FindWindowW(CLASS,None){if !background{let _=PostMessageW(Some(h),SHOW,WPARAM(0),LPARAM(0));}}
        let _=CloseHandle(mutex);return Ok(());
    }
    let _=SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    CoInitializeEx(None,COINIT_APARTMENTTHREADED).ok()?;
    win::register()?;
    let _=snapshot::register();
    let hi=GetModuleHandleW(None)?;
    let cls=WNDCLASSW{lpfnWndProc:Some(wnd),hInstance:hi.into(),hIcon:LoadIconW(Some(hi.into()),PCWSTR(101 as *const u16)).or_else(|_|LoadIconW(None,IDI_APPLICATION))?,lpszClassName:CLASS,hCursor:LoadCursorW(None,IDC_ARROW)?,hbrBackground:GetSysColorBrush(COLOR_WINDOW),..Default::default()};
    if RegisterClassW(&cls)==0{return Err(windows::core::Error::from_thread());}
    let dpi=GetDpiForSystem().max(96) as i32;
    let h=CreateWindowExW(WINDOW_EX_STYLE(0),CLASS,w!("DesktopReveal — настройки"),WS_POPUP|WS_SYSMENU|WS_MINIMIZEBOX|WS_MAXIMIZEBOX,CW_USEDEFAULT,CW_USEDEFAULT,scale(theme::WIDTH,dpi),scale(theme::HEIGHT,dpi),None,None,Some(hi.into()),None)?;
    let a=App::new(h)?;
    let show=!background||!a.tray;
    APP.with(|app|*app.borrow_mut()=Some(a));
    if show{let _=ShowWindow(h,SW_SHOW);let _=SetForegroundWindow(h);}
    let mut m=MSG::default();
    while GetMessageW(&mut m,None,0,0).0>0{if !IsDialogMessageW(h,&m).as_bool(){let _=TranslateMessage(&m);DispatchMessageW(&m);}}
    APP.with(|app|{app.borrow_mut().take();});
    CoUninitialize();let _=CloseHandle(mutex);Ok(())
}}
fn main(){
    let args:Vec<_>=std::env::args().skip(1).collect();
    if args.get(0).is_some_and(|s|s=="--restore-native-animation"){if let Some(name)=args.get(1){native::watchdog(name);}return;}
    if args.iter().any(|a|a=="--version"){unsafe{let _=AttachConsole(ATTACH_PARENT_PROCESS);}println!("DesktopReveal 0.1.4");return;}
    if args.iter().any(|a|a=="--quit"){unsafe{if let Ok(h)=FindWindowW(CLASS,None){let _=PostMessageW(Some(h),QUIT,WPARAM(0),LPARAM(0));}}return;}
    if let Err(e)=run(args.iter().any(|a| a=="--background")){unsafe{MessageBoxW(None,&HSTRING::from(e.to_string()),w!("DesktopReveal"),MB_OK|MB_ICONERROR);}}
}

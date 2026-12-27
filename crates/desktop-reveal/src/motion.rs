//! Desktop reveal/return with live DWM visuals on transient click-through windows.
//! The existing WinRust toggle still owns all actual minimize/restore state.
//! No application is moved, resized, hidden manually, captured to disk or injected.
use crate::win;
use smooth_compose::Thumbs;
use smooth_core::{rect, Rect};
use crate::config::Config;
use smooth_platform::util::{hwnd, monitors, Monitor};
use std::time::{Duration, Instant};
use windows::Win32::{Foundation::RECT, Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS}, UI::WindowsAndMessaging::GetWindowRect};
use winrust_common::desktop::{self, DesktopPlan};



#[derive(Clone, Copy)]
struct Frame {
    hwnd: isize,
    monitor: isize,
    area: Rect,
}

fn bounds(h: isize) -> Option<Rect> {
    unsafe {
        let mut r = RECT::default();
        if DwmGetWindowAttribute(hwnd(h), DWMWA_EXTENDED_FRAME_BOUNDS, (&mut r as *mut RECT).cast(), size_of::<RECT>() as u32).is_err() && GetWindowRect(hwnd(h), &mut r).is_err() {
            return None;
        }
        (r.right > r.left && r.bottom > r.top).then(|| rect(r.left as f32, r.top as f32, (r.right-r.left) as f32, (r.bottom-r.top) as f32))
    }
}

fn frames(plan: &DesktopPlan, screens: &[Monitor]) -> Vec<Frame> {
    plan.windows.iter().filter_map(|&h| {
        let r = bounds(h)?;
        // A window spanning monitors keeps its native Windows animation.
        let m = screens.iter().find(|m| r.x >= m.x as f32 - 2.0 && r.y >= m.y as f32 - 2.0 && r.right() <= (m.x+m.w) as f32 + 2.0 && r.bottom() <= (m.y+m.h) as f32 + 2.0)?;
        Some(Frame { hwnd: h, monitor: m.id, area: r.offset(-m.x as f32, -m.y as f32) })
    }).collect()
}

/// Translate completely past its nearest edge, leaving no object in the way.
fn edge(r: Rect, w: f32, h: f32, direction: u8, margin: f32) -> (f32, f32) {
    let dirs = [(-r.right()-margin, 0.0), (w-r.x+margin, 0.0), (0.0, -r.bottom()-margin), (0.0, h-r.y+margin)];
    if let Some(i)=direction.checked_sub(1).filter(|i| *i<4) {return dirs[i as usize];}
    dirs.into_iter().min_by(|a,b| (a.0.abs()+a.1.abs()).total_cmp(&(b.0.abs()+b.1.abs()))).unwrap()
}

struct ScreenFlight {
    window: isize,
    thumbs: Thumbs,
    regions:Vec<RECT>,
    cover:Option<crate::snapshot::Cover>,
}
impl ScreenFlight {
    fn new(m: &Monitor, list: &[(isize, Rect, (f32, f32))], restoring: bool, time: Duration) -> Option<Self> {
        let window = win::desktop_flight_window(m.x, m.y, m.w, m.h).ok()?;
                let regions=list.iter().map(|(_,r,_)|RECT{
            left:m.x+(r.x.floor()as i32).clamp(0,m.w),
            top:m.y+(r.y.floor()as i32).clamp(0,m.h),
            right:m.x+(r.right().ceil()as i32).clamp(0,m.w),
            bottom:m.y+(r.bottom().ceil()as i32).clamp(0,m.h)
        }).collect();
        let mut s = Self { window, thumbs: Thumbs::new(window),regions,cover:None };
        if !s.thumbs.sweep(list, restoring, time).unwrap_or(false) { return None; }
        win::visible(window, true);
        Some(s)
    }
}
impl Drop for ScreenFlight {
    fn drop(&mut self) {
        win::visible(self.window, false);
        self.thumbs.clear();
        win::destroy(self.window);
    }
}

/// Pre-arm the optional watchdog concurrently with the return animation;
/// the real windows are restored only at the actual compositor endpoint.
struct RestoreJob {
    signal: Option<std::sync::mpsc::Sender<()>>,
    done: std::sync::mpsc::Receiver<()>,
}
impl RestoreJob{
    fn new(primary:bool,suppress:bool)->Self{
        let (signal,go)=std::sync::mpsc::channel::<()>();
        let (complete,done)=std::sync::mpsc::channel::<()>();
        std::thread::spawn(move||{
            let prepared=if suppress{crate::native::Prepared::new()}else{None};
            if go.recv().is_err(){return;}
            let guard=prepared.and_then(|p|p.activate());
            if primary{desktop::toggle_primary_report();}else{desktop::toggle_report();}
            drop(guard);
            // The thumbnail remains visible until the real window's restore
            // messages have settled and the DWM composition has caught up.
            unsafe{let _=windows::Win32::Graphics::Dwm::DwmFlush();}
            let _=complete.send(());
        });
        Self{signal:Some(signal),done}
    }
    fn start(&mut self)->bool{self.signal.take().is_some_and(|s|s.send(()).is_ok())}
    fn finished(&self)->bool{!matches!(self.done.try_recv(),Err(std::sync::mpsc::TryRecvError::Empty))}
}

struct Flight {
    _screens: Vec<ScreenFlight>,
    deadline: Instant,
    pending: Option<DesktopPlan>,
    restore: Option<RestoreJob>,
    handoff_deadline: Option<Instant>,
    fading: bool,
    fade_start:Option<Instant>,
    primary: bool,
    suppress_native: bool,
}

#[derive(Default)]
pub struct DesktopMotion {
    flight: Option<Flight>,
    remembered: Vec<Frame>,
    previous_primary: bool,
}

impl DesktopMotion {
    pub fn toggle(&mut self, cfg: &Config) {
        // Ignore an extra press while the short transition completes.
        if self.flight.is_some() { return; }
        let primary=cfg.primary;
        if self.previous_primary != primary { self.remembered.clear(); self.previous_primary=primary; }
        let time=Duration::from_millis(cfg.duration_ms as u64);
        if !cfg.animation || (cfg.respect_system && !smooth_platform::util::system_look().animations) {
            self.remembered.clear();
            toggle(primary,false);
            return;
        }
        let Some(plan) = preview(primary) else { toggle(primary,false); return; };
        if plan.windows.is_empty() || plan.windows.len() > cfg.max_windows {
            self.remembered.clear();
            toggle(primary,false);
            return;
        }
        let screens = monitors();
        if !plan.restoring {
            self.remembered = frames(&plan, &screens);
        }
        let mut flights = Vec::new();
        for m in &screens {
            let list: Vec<_> = self.remembered.iter().filter(|f| f.monitor == m.id && plan.windows.contains(&f.hwnd))
                .filter(|f| f.area.x >= -2.0 && f.area.y >= -2.0 && f.area.right() <= m.w as f32 + 2.0 && f.area.bottom() <= m.h as f32 + 2.0)
                .map(|f| (f.hwnd, f.area, edge(f.area, m.w as f32, m.h as f32, cfg.direction, cfg.margin as f32))).collect();
            if !list.is_empty() {
                if let Some(s) = ScreenFlight::new(m, &list, plan.restoring, time) { flights.push(s); }
            }
        }
        if flights.is_empty() {
            if plan.restoring { self.remembered.clear(); }
            toggle(primary,false);
            return;
        }
        if !plan.restoring { toggle(primary,cfg.suppress_native); }
        let restore=plan.restoring.then(||RestoreJob::new(primary,cfg.suppress_native));
        self.flight = Some(Flight { _screens: flights, deadline: Instant::now()+time, pending: plan.restoring.then_some(plan), primary, suppress_native: cfg.suppress_native, restore, handoff_deadline:None, fading:false,fade_start:None });
    }

    pub fn active(&self) -> bool { self.flight.is_some() }
    pub fn cancel(&mut self) { self.flight=None; }

    /// The compositor runs the animation. Wake Rust only at completion to
    /// hand a returning window back to the original native desktop toggle.
    pub fn tick(&mut self, now: Instant, safe: bool) -> Option<Instant> {
        if !safe || (self.flight.is_some() && smooth_platform::wins::game_running()) {
            self.flight = None;
            self.remembered.clear();
            return None;
        }
        let flight = self.flight.as_mut()?;
                if flight.fading {
            if now>=flight.deadline {self.flight=None;return None;}
            if let Some(start)=flight.fade_start {
                let t=(now.saturating_duration_since(start).as_secs_f32()/0.10).clamp(0.,1.);
                let alpha=((1.-t*t*(3.-2.*t))*255.).round()as u8;
                let mut covered=false;
                for s in &flight._screens {if let Some(c)=&s.cover{c.opacity(alpha);covered=true;}}
                if covered {return Some((now+Duration::from_millis(10)).min(flight.deadline));}
            }
            return Some(flight.deadline);
        }
        if let Some(limit)=flight.handoff_deadline {
            if flight.restore.as_ref().is_some_and(|j|j.finished())||now>=limit {
                let fade=Duration::from_millis(100);
                let mut animated=false;
                for screen in &mut flight._screens {if screen.cover.is_some(){animated=true;}else{animated|=screen.thumbs.fade_out(fade).unwrap_or(false);}}
                if animated {flight.handoff_deadline=None;flight.fading=true;flight.fade_start=Some(now);flight.deadline=now+fade+Duration::from_millis(12);return Some(now+Duration::from_millis(10));}
                self.flight=None;return None;
            }
            return Some((now+Duration::from_millis(12)).min(limit));
        }
        if now < flight.deadline { return Some(flight.deadline); }
        if let Some(plan) = flight.pending.take() {
            if preview(flight.primary).as_ref() == Some(&plan) {
                                // The live DWM thumbnail may blink when the native app
                // swaps its minimized surface for the live one. Freeze the
                // last displayed frame before we request that swap.
                unsafe{let _=windows::Win32::Graphics::Dwm::DwmFlush();}
                for screen in &mut flight._screens {
                    screen.cover=crate::snapshot::Cover::capture(&screen.regions);
                }
                if flight._screens.iter().any(|s|s.cover.is_some()) {
                    let committed=unsafe{windows::Win32::Graphics::Dwm::DwmFlush().is_ok()};
                    for s in &mut flight._screens {if s.cover.is_some(){if committed{win::visible(s.window,false);}else{s.cover=None;}}}
                }
                if flight.restore.as_mut().is_some_and(|j|j.start()) {
                    // Hold the final live thumbnail instead of exposing an
                    // empty desktop while a delayed application restores.
                    let limit=Instant::now()+Duration::from_millis(500);
                    flight.handoff_deadline=Some(limit);
                    self.remembered.clear();
                    return Some(now+Duration::from_millis(12));
                }
                toggle(flight.primary,flight.suppress_native);
                flight.deadline=now+Duration::from_millis(150);
                self.remembered.clear();
                return Some(flight.deadline);
            }
        }
        self.flight = None;
        None
    }
}

fn toggle(primary: bool, suppress: bool) {
    if !suppress { if primary {desktop::toggle_primary()} else {desktop::toggle()} return; }
    std::thread::spawn(move || {
        let _guard=crate::native::Guard::disable();
        if primary {desktop::toggle_primary_report();} else {desktop::toggle_report();}
    });
}
fn preview(primary: bool)->Option<DesktopPlan>{if primary{desktop::preview_primary()}else{desktop::preview()}}

#[test]
fn nearest_edge_moves_the_entire_window_off_screen() {
    for (w,h) in [(1920.0,1080.0),(2560.0,1440.0),(900.0,1600.0)] {
        for r in [rect(0.0,0.0,w,h), rect(20.0,30.0,300.0,200.0),rect(w-350.0,h-260.0,330.0,250.0),rect(w/2.0-100.0,h/2.0-80.0,200.0,160.0)] {
            let (x,y)=edge(r,w,h,0,8.0);
            assert!(x==0.0 || y==0.0);
            let out=r.offset(x,y);
            assert!(out.right()<=0.0 || out.x>=w || out.bottom()<=0.0 || out.y>=h);
        }
    }
}

#[test]
fn forced_directions_and_margin() {
    let r=rect(100.0,100.0,200.0,150.0);
    assert_eq!(edge(r,1920.0,1080.0,1,16.0),(-316.0,0.0));
    assert_eq!(edge(r,1920.0,1080.0,2,16.0),(1836.0,0.0));
    assert_eq!(edge(r,1920.0,1080.0,3,16.0),(0.0,-266.0));
    assert_eq!(edge(r,1920.0,1080.0,4,16.0),(0.0,996.0));
}

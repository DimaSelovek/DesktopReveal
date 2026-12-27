//! Observe desktop clicks without stealing input from Explorer.
use smooth_platform::util::hwnd;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::{
    Foundation::*,
    System::Com::*,
    UI::{Accessibility::*, Input::{KeyboardAndMouse::*, *}, WindowsAndMessaging::*},
};

pub const CLICK: u32 = WM_APP + 33;
thread_local! {
    static DOWN: Cell<Option<(POINT, Instant)>> = const { Cell::new(None) };
    static LAST: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub fn listen(host: isize, on: bool) -> windows::core::Result<()> {
    DOWN.set(None);
    let device = RAWINPUTDEVICE {
        usUsagePage: 1, usUsage: 2,
        dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
        hwndTarget: if on { hwnd(host) } else { HWND::default() },
    };
    unsafe { RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32) }
}

fn class(h: HWND) -> String {
    let mut name = [0; 64];
    let len = unsafe { GetClassNameW(h, &mut name) };
    String::from_utf16_lossy(&name[..len as usize])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DesktopHit {
    Background(HWND),
    Icons(HWND),
}

fn desktop(pt: POINT) -> Option<DesktopHit> {
    unsafe {
        let h = WindowFromPoint(pt);
        let kind = class(h);
        let root = GetAncestor(h, GA_ROOT);
        if !matches!(class(root).as_str(), "WorkerW" | "Progman") { return None; }
        // Only the actual Windows shell can own the desktop (not an app that
        // happens to use one of these class names).
        let (mut owner, mut shell) = (0, 0);
        GetWindowThreadProcessId(h, Some(&mut owner));
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut shell));
        if owner == 0 || owner != shell { return None; }
        match kind.as_str() {
            "SysListView32" if class(GetParent(h).ok()?) == "SHELLDLL_DefView" => Some(DesktopHit::Icons(h)),
            "SHELLDLL_DefView" => {
                // With desktop icons hidden (including configurations using
                // Wallpaper Engine), Explorer's view itself receives clicks.
                // If a visible icon list exists, fail closed on ambiguous hits.
                let list = FindWindowExW(Some(h), None, windows::core::w!("SysListView32"), None).ok();
                if list.is_some_and(|list| IsWindowVisible(list).as_bool()) { None }
                else { Some(DesktopHit::Background(h)) }
            }
            _ => None,
        }
    }
}

fn inside(r: RECT, pt: POINT) -> bool {
    r.left <= pt.x && pt.x < r.right && r.top <= pt.y && pt.y < r.bottom
}

// Query the Explorer list itself rather than the topmost UIA element at the
// point: the invisible RustShell overlay can otherwise mask the desktop in UIA.
fn empty(pt: POINT) -> windows::core::Result<bool> {
    let Some(hit) = desktop(pt) else { return Ok(false); };
    let DesktopHit::Icons(h) = hit else { return Ok(desktop(pt) == Some(hit)); };
    unsafe {
        let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let list = automation.ElementFromHandle(h)?;
        if list.CurrentControlType()? != UIA_ListControlTypeId || list.CurrentNativeWindowHandle()? != h
            || !inside(list.CurrentBoundingRectangle()?, pt) { return Ok(false); }
        let children = list.FindAll(TreeScope_Children, &automation.CreateTrueCondition()?)?;
        let count = children.Length()?;
        // Never block indefinitely checking a desktop with an extreme item count.
        if !(0..=512).contains(&count) { return Ok(false); }
        for i in 0..count {
            let item = children.GetElement(i)?;
            if !item.CurrentIsOffscreen()?.as_bool() && inside(item.CurrentBoundingRectangle()?, pt) {
                return Ok(false);
            }
        }
        Ok(desktop(pt) == Some(hit))
    }
}

fn moved(start: POINT, end: POINT) -> bool {
    start.x.abs_diff(end.x) > 4 || start.y.abs_diff(end.y) > 4
}

pub fn raw(host: isize, param: LPARAM, ctrl: bool) {
    static CHECKING: AtomicBool = AtomicBool::new(false);
    unsafe {
        let mut data = RAWINPUT::default();
        let mut size = size_of::<RAWINPUT>() as u32;
        let n = GetRawInputData(HRAWINPUT(param.0 as _), RID_INPUT, Some((&raw mut data).cast()), &mut size, size_of::<RAWINPUTHEADER>() as u32);
        if n != size_of::<RAWINPUT>() as u32 || data.header.dwType != RIM_TYPEMOUSE.0 { return; }
        let buttons = data.data.mouse.Anonymous.Anonymous.usButtonFlags;
        let down = buttons & 1 != 0;
        let up = buttons & 2 != 0;
        if !down && DOWN.get().is_none() { return; }
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_err() || ([VK_MENU,VK_SHIFT,VK_LWIN,VK_RWIN,VK_RBUTTON].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0) || (GetAsyncKeyState(VK_CONTROL.0 as i32) < 0) != ctrl) {
            DOWN.set(None);
            return;
        }
        if down {
            DOWN.set(desktop(pt).map(|_| (pt, Instant::now())));
        }
        let Some((start, time)) = DOWN.get() else { return };
        if moved(start, pt) || time.elapsed() > Duration::from_millis(500) {
            DOWN.set(None);
            return;
        }
        if !up { return; }
        DOWN.set(None);
        if desktop(pt).is_none() || LAST.get().is_some_and(|t| t.elapsed().as_millis() < GetDoubleClickTime() as u128) { return; }
        if CHECKING.swap(true, Ordering::AcqRel) { return; }
        LAST.set(Some(Instant::now()));
        if std::thread::Builder::new().name("desktop-hit-test".into()).spawn(move || {
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() {
                if empty(pt).unwrap_or(false) && time.elapsed() < Duration::from_millis(750) {
                    let _ = PostMessageW(Some(hwnd(host)), CLICK, WPARAM(0), LPARAM(0));
                }
                CoUninitialize();
            }
            CHECKING.store(false, Ordering::Release);
        }).is_err() { CHECKING.store(false, Ordering::Release); }
    }
}

#[test]
fn desktop_drag_is_not_a_click() {
    let start = POINT { x: -210, y: 87 };
    assert!(!moved(start, POINT { x: -208, y: 87 }));
    assert!(moved(start, POINT { x: -210, y: 95 }));
}

#[test]
fn desktop_hit_rect_excludes_icon_and_accepts_only_inside() {
    let icon = RECT { left: -200, top: 100, right: -150, bottom: 160 };
    assert!(inside(icon, POINT { x: -180, y: 120 }));
    assert!(!inside(icon, POINT { x: -150, y: 120 }));
    assert!(!inside(icon, POINT { x: -201, y: 120 }));
}

#[test]
#[ignore = "read-only check of a real empty desktop point; set SMOOTH_DESKTOP_POINT=x,y"]
fn real_desktop_hit() {
    let point = std::env::var("SMOOTH_DESKTOP_POINT").expect("desktop point");
    let (x, y) = point.split_once(',').unwrap();
    let pt = POINT { x: x.parse().unwrap(), y: y.parse().unwrap() };
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap(); }
    let hit = desktop(pt);
    let result = empty(pt).unwrap_or(false);
    unsafe { CoUninitialize(); }
    println!("Desktop hit: {hit:?}; empty: {result}");
    assert!(result, "desktop point not recognized: {hit:?}");
}

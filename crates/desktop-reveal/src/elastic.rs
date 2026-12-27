//! Small, event-driven spring for pointer-driven glass controls.
//! No global hooks, polling, or idle animation.
use std::{cell::RefCell,collections::HashMap,time::Instant};
use windows::Win32::{Foundation::*,Graphics::Gdi::InvalidateRect,UI::{HiDpi::GetDpiForWindow,Input::KeyboardAndMouse::{GetCapture,ReleaseCapture,SetCapture,SetFocus},Shell::{DefSubclassProc,RemoveWindowSubclass,SetWindowSubclass},WindowsAndMessaging::*}};
const SUBCLASS:usize=0x5E11;
#[derive(Clone,Copy,Default,Debug)]
pub struct Pose{pub stretch:f32,pub x:f32,pub y:f32,pub held:bool,pub progress:Option<f32>}
#[derive(Clone,Copy,Default,Debug)]
struct Axis{value:f32,velocity:f32,target:f32}
impl Axis {
 fn step(&mut self,secs:f32){
  let count=(secs/0.004).ceil().max(1.)as usize;let dt=secs/count as f32;
  for _ in 0..count{self.velocity+=(370.*(self.target-self.value)-24.*self.velocity)*dt;self.value+=self.velocity*dt;}
  if (self.value-self.target).abs()<0.004&&self.velocity.abs()<0.05{self.value=self.target;self.velocity=0.;}
 }
 fn moving(self)->bool{self.value!=self.target||self.velocity!=0.}
}
#[derive(Clone,Copy)]
struct Gesture{
 toggle:bool,held:bool,drag_switch:bool,start_x:f32,start_y:f32,start_value:f32,progress:Option<f32>,
 scale:Axis,x:Axis,y:Axis,last:Instant,
}
impl Gesture{
 fn new(toggle:bool)->Self{Self{toggle,held:false,drag_switch:false,start_x:0.,start_y:0.,start_value:0.,progress:None,scale:Axis::default(),x:Axis::default(),y:Axis::default(),last:Instant::now()}}
 fn advance(&mut self){let now=Instant::now();let dt=now.duration_since(self.last).as_secs_f32().min(0.06);self.last=now;self.scale.step(dt);self.x.step(dt);self.y.step(dt);}
 fn press(&mut self,x:f32,y:f32,drag:bool,on:bool){self.advance();self.held=true;self.drag_switch=drag;self.start_x=x;self.start_y=y;self.start_value=on as u8 as f32;self.progress=if drag{Some(self.start_value)}else{None};self.scale.target=1.;self.x.target=0.;self.y.target=0.;}
 fn move_to(&mut self,x:f32,y:f32){
  if !self.held{return}self.advance();let dx=x-self.start_x;let dy=y-self.start_y;
  self.x.target=(dx/22.).tanh();self.y.target=(dy/16.).tanh();
  if self.drag_switch{self.progress=Some(slide(self.start_value,dx));}
 }
 fn release(&mut self){self.advance();self.held=false;self.drag_switch=false;self.progress=None;self.scale.target=0.;self.x.target=0.;self.y.target=0.;}
 fn pose(self)->Pose{Pose{stretch:self.scale.value.clamp(0.,1.16),x:self.x.value.clamp(-1.1,1.1),y:self.y.value.clamp(-1.1,1.1),held:self.held,progress:self.progress}}
 fn busy(self)->bool{self.scale.moving()||self.x.moving()||self.y.moving()}
}
fn slide(from:f32,dx:f32)->f32{(from+dx/16.).clamp(0.,1.)}
thread_local!{static STATES:RefCell<HashMap<isize,Gesture>>=RefCell::new(HashMap::new());}
pub fn attach(h:HWND,toggle:bool){STATES.with(|s|s.borrow_mut().insert(h.0 as isize,Gesture::new(toggle)));unsafe{let _=SetWindowSubclass(h,Some(proc),SUBCLASS,0);}}
pub fn pose(h:HWND)->Pose{STATES.with(|s|s.borrow().get(&(h.0 as isize)).map(|g|g.pose()).unwrap_or_default())}
pub fn tick()->bool{
 let (redraw,busy)=STATES.with(|s|{let mut all=s.borrow_mut();let mut redraw=Vec::new();let mut busy=false;for(k,g)in all.iter_mut(){if g.busy(){g.advance();redraw.push(*k);}busy|=g.busy();}(redraw,busy)});
 for h in redraw{unsafe{let _=InvalidateRect(Some(HWND(h as _)),None,false);}}
 busy
}
fn repr(h:HWND){unsafe{let _=InvalidateRect(Some(h),None,false);if let Ok(parent)=GetParent(h){SetTimer(Some(parent),crate::theme::SWITCH_TIMER,10,None);}}}
fn point(l:LPARAM,d:f32)->(f32,f32){(((l.0&0xffff)as i16)as f32/d,(((l.0>>16)&0xffff)as i16)as f32/d)}
unsafe extern "system" fn proc(h:HWND,m:u32,w:WPARAM,l:LPARAM,_id:usize,_data:usize)->LRESULT{
 let key=h.0 as isize;let toggle=STATES.with(|s|s.borrow().get(&key).map(|g|g.toggle).unwrap_or(false));
 let d=unsafe{GetDpiForWindow(h)}.max(96)as f32/96.;
 match m {
  WM_LBUTTONDOWN=>{
   let (x,y)=point(l,d);let mut r=RECT::default();unsafe{let _=GetClientRect(h,&mut r);}
   let drag=toggle&&x>(r.right as f32/d-55.);let on=toggle&&crate::theme::checked(h);
   STATES.with(|s|if let Some(g)=s.borrow_mut().get_mut(&key){g.press(x,y,drag,on);});repr(h);
   if toggle{unsafe{let _=SetFocus(Some(h));SetCapture(h);}return LRESULT(0);}
  }
  WM_MOUSEMOVE=>{
   let (x,y)=point(l,d);let held=STATES.with(|s|{let mut s=s.borrow_mut();if let Some(g)=s.get_mut(&key){let held=g.held;if held{g.move_to(x,y);}held}else{false}});
   if held{repr(h);if toggle{return LRESULT(0);}}
  }
  WM_LBUTTONUP=>{
   let(x,y)=point(l,d);let mut r=RECT::default();unsafe{let _=GetClientRect(h,&mut r);}
   let outcome=STATES.with(|s|{let mut all=s.borrow_mut();let g=all.get_mut(&key)?;if !g.held{return None}g.move_to(x,y);
    let intent=if toggle{let within=y>=-12.&&y<=r.bottom as f32/d+12.;let actual=if g.drag_switch&&(x-g.start_x).abs()>4.&&within{g.progress.unwrap_or(g.start_value)>=0.5}else if x>=0.&&x<=r.right as f32/d&&y>=0.&&y<=r.bottom as f32/d{g.start_value<0.5}else{g.start_value>=0.5};Some((actual,g.progress))}else{None};
    g.release();intent});repr(h);
   if toggle{unsafe{if GetCapture()==h{let _=ReleaseCapture();}}if let Some((on,from))=outcome{crate::theme::finish_switch(h,on,from);}return LRESULT(0);}
  }
  WM_CAPTURECHANGED|WM_CANCELMODE=>{
   let from=STATES.with(|s|{let mut all=s.borrow_mut();let g=all.get_mut(&key)?;if !g.held{return None}let v=g.progress;g.release();v});
   if toggle&&from.is_some(){crate::theme::finish_switch(h,crate::theme::checked(h),from);}repr(h);
  }
  WM_NCDESTROY=>{STATES.with(|s|s.borrow_mut().remove(&key));unsafe{let _=RemoveWindowSubclass(h,Some(proc),SUBCLASS);}}
  _=>{}
 }
 unsafe{DefSubclassProc(h,m,w,l)}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn slide_has_clamped_endpoints(){assert_eq!(slide(0.,22.),1.);assert_eq!(slide(1.,-22.),0.);assert_eq!(slide(0.,8.),0.5);}
 #[test]fn spring_returns_to_rest(){let mut a=Axis{target:1.,..Default::default()};for _ in 0..80{a.step(0.01);}assert!((a.value-1.).abs()<0.005);a.target=0.;for _ in 0..80{a.step(0.01);}assert_eq!(a.value,0.);assert!(!a.moving());}
}

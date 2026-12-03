//! Windows cursor construction policy; Win32/COM calls stay behind typed callbacks.
use std::ffi::c_void;
#[repr(C)]
pub struct Value { pub a:isize,pub b:isize,pub x:f32,pub y:f32 }
type Native=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Bridge { context:*mut c_void,native:Native,value:Value }
impl Bridge {
    fn call(&mut self,op:u32)->Option<isize>{unsafe{(self.native)(self.context,op,&mut self.value)}.then_some(self.value.a)}
    fn arg(&mut self,op:u32,a:isize)->Option<isize>{self.value.a=a;self.call(op)}
}
const ARROW:[[f32;2];7]=[
    [32.0-12.73606,32.0-19.04075],[32.0-7.80159,32.0-19.04075],
    [32.0-9.82813,32.0-14.91828],[32.0-6.88341,32.0-13.42515],
    [32.0-4.62301,32.0-18.05872],[32.0-1.26394,32.0-14.78295],
    [32.0-1.26394,32.0-30.57485],
];
#[unsafe(no_mangle)]
pub extern "C" fn notex_windows_cursor_scale(width:i32)->f32{width as f32/32.0}
fn run(b:&mut Bridge,kind:u32)->Option<isize>{
    match kind {
        0=>{if b.call(0)?==0{return Some(0)}b.call(1)?;let width=b.call(2)?;b.arg(3,width-1)?;let cursor=b.call(4)?;b.call(5)?;Some(cursor)}
        1=>{
            if b.call(0)?==0{return Some(0)}
            if b.call(1)?<0 || b.call(2)?==0{return Some(0)}
            if b.call(3)?<0{return Some(0)}b.call(4)?;
            b.call(5)?;let scale=b.value.x;
            for (i,point) in ARROW.iter().enumerate(){b.value.x=point[0]*scale;b.value.y=point[1]*scale;b.arg(6,i as isize)?;}
            if b.call(7)?==0 || b.call(8)?==0{return Some(0)}
            b.call(9)?;for i in 1..7{b.arg(10,i)?;}b.call(11)?;
            if b.call(12)?<0{return Some(0)}
            if b.call(13)?!=0{b.call(14)?;}b.call(15)?;
            if b.call(16)?!=0{b.call(17)?;}b.call(18)?;
            Some(isize::from(b.call(19)?>=0))
        }
        2=>{
            if b.call(0)?!=0{return Some(0)}b.call(1)?;let scale=b.value.x;
            for(i,point)in ARROW.iter().enumerate(){b.value.x=point[0]*scale;b.value.y=point[1]*scale;b.arg(2,i as isize)?;}
            let width=b.call(3)?;if width as u32>1{b.arg(4,width)?;}else{b.call(5)?;}
            for op in 6..15{b.call(op)?;}
            let count=(b.call(15)? as i32).wrapping_mul(b.call(16)? as i32);
            for _ in 0..count{let pointer=b.call(17)? as *mut u32;unsafe{if *pointer!=0{*pointer|=0xff000000;}}
                b.arg(18,pointer.wrapping_add(1)as isize)?;}
            Some(0)
        }
        3=>{
            let mut base=0u32;
            if b.call(0)?==0{if b.call(1)?!=0{base=(b.call(2)?as u32 & !15).min(256);}b.call(3)?;}
            if base>32{b.arg(4,base as isize)?;b.call(5)?;}else{b.call(6)?;b.call(7)?;b.call(8)?;}
            if b.call(9)?==0{return Some(0)}b.call(10)?;
            if b.call(11)?==0{if b.call(12)?!=0{match b.call(13)?as u32{1|4=>{b.call(14)?;},6 if b.call(15)?!=0=> {b.call(16)?;},_=>{}}}b.call(17)?;}
            b.call(18)?;b.call(19)
        }
        4=>{let cursor=b.call(0)?;b.arg(1,match cursor{1=>0,3=>1,4=>2,5=>3,6=>4,8=>5,_=>6})?;Some(0)}
        5=>{let popup=b.call(0)?!=0;b.arg(1,isize::from(popup))?;
            if b.call(0)?!=0{match b.call(2)?{4=>{b.call(3)?;},5=>{},_=>{b.call(4)?;}}}
            else{b.call(5)?;b.call(3)?;b.call(4)?;}Some(0)}
        _=>None,
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn notex_windows_platform_cursor(context:*mut c_void,native:Native,kind:u32)->isize{
    run(&mut Bridge{context,native,value:Value{a:0,b:0,x:0.,y:0.}},kind).unwrap_or(0)
}

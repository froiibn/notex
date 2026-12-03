//! Popup work-area fitting and monitor/window geometry policies.
use std::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]struct Value{left:f64,top:f64,right:f64,bottom:f64,a:isize,b:isize}
impl Value{fn shift(&mut self,x:f64,y:f64){self.left+=x;self.right+=x;self.top+=y;self.bottom+=y;}}
type Native=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_windows_platform_geometry(owner:*mut c_void,native:Native,kind:u32,value:*mut Value){
 let query=|op|unsafe{native(owner,op,value)}.then(||unsafe{value.read()});
 let store=|v|unsafe{value.write(v)};
 let run=||->Option<()>{match kind{
  0=>{
   if query(0)?.a!=0{query(1)?;}else if query(2)?.a!=0{query(3)?;}else{store(Value::default());}
  }
  1=>{
   let mut rectangle=unsafe{value.read()};
   if (query(0)?.a as u32)&0x80000000!=0{
    let point=query(1)?;rectangle.shift(point.a as f64,point.b as f64);store(rectangle);
    let work=query(2)?;
    if work.left<work.right{
     if rectangle.right>work.right{rectangle.shift(work.right-rectangle.right,0.0);}
     if rectangle.bottom>work.bottom{rectangle.shift(0.0,work.bottom-rectangle.bottom);}
     if rectangle.left<work.left{rectangle.shift(work.left-rectangle.left,0.0);}
     if rectangle.top<work.top{rectangle.shift(0.0,work.top-rectangle.top);}
    }
   }
   store(rectangle);query(3)?;
  }
  2=>{
   let point=unsafe{value.read()};let position=query(0)?;
   store(Value{left:point.left+position.left,top:point.top+position.top,..Value::default()});
   let work=query(1)?;
   if work.left<work.right{store(Value{left:work.left-position.left,top:work.top-position.top,right:work.right-position.left,bottom:work.bottom-position.top,..Value::default()});}else{store(Value::default());}
  }
  _=>{},
 };Some(())};let _=run();
}

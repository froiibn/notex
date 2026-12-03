//! Caret slop/strict/jump/even viewport visibility policy.
use core::ffi::c_void;
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Rect{left:f64,top:f64,right:f64,bottom:f64}
#[repr(C)]#[derive(Clone,Copy,Default)]pub struct Value{a:isize,b:isize,x:f64,y:f64,rect:Rect}
#[repr(C)]#[derive(Clone,Copy)]pub struct Request{options:u32,x_policy:i32,x_slop:i32,y_policy:i32,y_slop:i32,reserved:u32}
type Call=unsafe extern "C" fn(*mut c_void,u32,*mut Value)->bool;
struct Editor{context:*mut c_void,call:Call}
impl Editor{
 fn q(&self,op:u32)->Result<Value,()>{let mut v=Value::default();if unsafe{(self.call)(self.context,op,&mut v)}{Ok(v)}else{Err(())}}
 fn s(&self,op:u32)->Result<isize,()>{Ok(self.q(op)?.a)}
 fn run(&self,r:Request)->Result<Value,()>{
  let rect=self.q(0)?.rect;let origin=self.q(1)?;let mut point=self.q(2)?;point.x+=origin.x;point.y+=origin.y;
  let mut anchor=self.q(3)?;anchor.x+=origin.x;anchor.y+=origin.y;let bottom=point.y+self.s(4)?as f64-1.0;
  let mut x=self.s(5)?as i32;let mut top=self.s(6)?;
  if rect.bottom-rect.top<=0.0||rect.right-rect.left<=0.0{return Ok(Value{a:x as isize,b:top,..Value::default()});}
  if r.options&2!=0&&(point.y<rect.top||bottom>=rect.bottom||r.y_policy&4!=0){
   let caret=self.s(7)?;let screen=self.s(8)?;let half=(screen-1).max(2)/2;
   let slop=r.y_policy&1!=0;let strict=r.y_policy&4!=0;let jump=r.y_policy&16!=0;let even=r.y_policy&8!=0;
   if slop{
    if strict{
     let (margin_top,margin_bottom)=if r.options&1==0{(0,0)}else{let margin=(r.y_slop as isize).clamp(1,half);(margin,if even{margin}else{screen-margin-1})};
     let move_top=if even&&jump{(r.y_slop.wrapping_mul(3)as isize).clamp(1,half)}else{margin_top};
     let move_bottom=if even{move_top}else{screen-move_top-1};
     if caret<self.s(6)?+margin_top{top=caret-move_top;}else if caret>self.s(6)?+screen-1-margin_bottom{top=caret-screen+1+move_bottom;}
    }else{
     let move_top=(if jump{r.y_slop.wrapping_mul(3)}else{r.y_slop}as isize).clamp(1,half);let move_bottom=if even{move_top}else{screen-move_top-1};
     if caret<self.s(6)?{top=caret-move_top;}else if caret>self.s(6)?+screen-1{top=caret-screen+1+move_bottom;}
    }
   }else if !strict&&!jump{
    if caret<self.s(6)?{top=caret;}else if caret>self.s(6)?+screen-1{top=if even{caret-screen+1}else{caret};}
   }else{top=if even{caret-half}else{caret};}
   if self.s(9)?==0{let other=self.s(10)?;if other<caret{top=top.min(other);top=top.max(caret-self.s(8)?);}else{top=top.max(other-self.s(8)?);top=top.min(caret);}}
   top=top.clamp(0,self.s(11)?);
  }
  if r.options&4!=0&&self.s(12)?==0{
   let width=(rect.right-rect.left)as i32;let half=(width-4).max(4)/2;
   let slop=r.x_policy&1!=0;let strict=r.x_policy&4!=0;let jump=r.x_policy&16!=0;let even=r.x_policy&8!=0;
   if slop{
    if strict{
     let (left,right)=if r.options&1==0{(2,2)}else{let right=r.x_slop.clamp(2,half);(if even{right}else{width-right-4},right)};
     let movement=if jump&&even{r.x_slop.wrapping_mul(3).clamp(1,half)}else{0};
     if point.x<rect.left+left as f64{if jump&&even{x=x.wrapping_sub(movement);}else{x=x.wrapping_sub(((rect.left+left as f64)-point.x)as i32);}}
     else if point.x>=rect.right-right as f64{if jump&&even{x=x.wrapping_add(movement);}else{x=x.wrapping_add((point.x-(rect.right-right as f64)+1.0)as i32);}}
    }else{
     let right=(if jump{r.x_slop.wrapping_mul(3)}else{r.x_slop}).clamp(1,half);let left=if even{right}else{width-right-4};
     if point.x<rect.left{x=x.wrapping_sub(left);}else if point.x>=rect.right{x=x.wrapping_add(right);}
    }
   }else if strict||(jump&&(point.x<rect.left||point.x>=rect.right)){
    x=x.wrapping_add(if even{(point.x-rect.left-half as f64)as i32}else{(point.x-rect.right+1.0)as i32});
   }else if point.x<rect.left{
    if even{x=x.wrapping_sub((rect.left-point.x)as i32);}else{x=x.wrapping_add((point.x-rect.right)as i32).wrapping_add(1);}
   }else if point.x>=rect.right{x=x.wrapping_add((point.x-rect.right)as i32).wrapping_add(1);}
   let offset=self.s(5)?as f64;
   if point.x+offset<rect.left+x as f64{x=((point.x+self.s(5)?as f64-rect.left)as i32).wrapping_sub(2);}
   else if point.x+self.s(5)?as f64>=rect.right+x as f64{x=((point.x+self.s(5)?as f64-rect.right)as i32).wrapping_add(2);if self.s(13)?!=0||self.s(14)?!=0{x=x.wrapping_add(self.q(15)?.x as i32);}}
   if self.s(9)?==0{
    if anchor.x<point.x{
     let maximum=((anchor.x+self.s(5)?as f64-rect.left)as i32).wrapping_sub(1);let minimum=((point.x+self.s(5)?as f64-rect.right)as i32).wrapping_add(1);x=x.min(maximum);x=x.max(minimum);
    }else{
     let minimum=((anchor.x+self.s(5)?as f64-rect.right)as i32).wrapping_add(1);let maximum=((point.x+self.s(5)?as f64-rect.left)as i32).wrapping_sub(1);x=x.max(minimum);x=x.min(maximum);
    }
   }
   x=x.max(0);
  }
  Ok(Value{a:x as isize,b:top,..Value::default()})
 }
}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_editor_visibility(context:*mut c_void,request:*const Request,out:*mut Value,call:Call)->bool{match(Editor{context,call}).run(unsafe{request.read()}){Ok(value)=>{unsafe{out.write(value)};true},Err(())=>false}}

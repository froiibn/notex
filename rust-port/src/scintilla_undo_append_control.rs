//! Apply undo append plans with native action/scrap ownership and exact failure order.
use std::ffi::c_void;
#[repr(C)]
#[derive(Clone,Copy)]
pub struct UndoState{current:i32,save_point:i32,tentative:i32,depth:i32,detach:i32,detached:bool}
#[repr(C)]
#[derive(Clone,Copy)]
pub struct Incoming{position:isize,length:isize,kind:u8,coalesces:bool}
#[repr(C)]
#[derive(Clone,Copy)]
pub struct Plan{save_point:i32,detach:i32,detached:bool,start_sequence:bool,may_coalesce:bool}
#[repr(C)]
pub struct Request{state:UndoState,incoming:Incoming,plan:Plan,history:*const c_void,result:*const u8,index:i32,action_count:isize}
type Call=unsafe extern "C" fn(*mut c_void,i32,*mut Request)->bool;
fn invoke(ctx:*mut c_void,call:Call,op:i32,r:*mut Request)->bool{unsafe{call(ctx,op,r)}}
unsafe extern "C"{fn notex_undo_plan_append(state:*const UndoState,incoming:*const Incoming,history:*const c_void)->Plan;}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_undo_append_control(ctx:*mut c_void,call:Call,r:*mut Request)->bool{
 macro_rules! call{($op:expr)=>{if !invoke(ctx,call,$op,r){return false;}}}
 call!(0);
 unsafe{(*r).plan=notex_undo_plan_append(&(*r).state,&(*r).incoming,(*r).history);}
 call!(1);call!(if unsafe{(*r).plan.detached}{2}else{3});call!(4);
 if unsafe{(*r).state.current>0&&(*r).plan.start_sequence}{unsafe{(*r).index=(*r).state.current.wrapping_sub(1);}call!(5);}
 if unsafe{(*r).incoming.length}!=0{call!(6);}else{unsafe{(*r).result=std::ptr::null();}}
 call!(7);
 if unsafe{(*r).state.current as isize>=(*r).action_count}{call!(8);}else{unsafe{(*r).index=(*r).state.current.wrapping_add(1);}call!(9);}
 call!(10);unsafe{(*r).index=(*r).state.current.wrapping_add(1);}call!(11);true
}

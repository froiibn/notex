use std::ffi::c_void;
type Callback=unsafe extern "C" fn(*mut c_void,u32,*mut Frame)->bool;
#[repr(C)]pub struct Frame{block:i32,value:i32,extra:i32}
unsafe extern "C"{fn notex_substyle_allocate(block:i32,allocated:i32,number:i32,available:i32,first:i32,start:*mut i32,next:*mut i32)->bool;}
#[unsafe(no_mangle)]pub extern "C" fn notex_substyle_increment(value:i32)->i32{value.wrapping_add(1)}
#[unsafe(no_mangle)]pub unsafe extern "C" fn notex_substyle_control(context:*mut c_void,kind:u32,input:i32,number:i32,available:i32,first:i32,allocated:*mut i32,callback:Callback)->i32{
 let mut frame=Frame{block:0,value:input,extra:number};
 macro_rules! call{($op:expr)=>{if !unsafe{callback(context,$op,&mut frame)}{return -1}}}
 call!(if kind<=2{0}else{1});
 if kind==0{let mut start=0;let mut next=unsafe{*allocated};if !unsafe{notex_substyle_allocate(frame.block,next,number,available,first,&mut start,&mut next)}{return -1}
unsafe{*allocated=next};frame.value=start;call!(2);return start}
 if frame.block<0{return match kind{1=>-1,2=>0,3=>input,_=>0}}
 match kind{1=>call!(3),2=>call!(4),3=>call!(5),4=>call!(6),_=>return 0};frame.value
}

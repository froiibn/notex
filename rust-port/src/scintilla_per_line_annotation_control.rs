//! Annotation line insertion/removal and packed-record query policies.
use std::ffi::c_void;
#[repr(C)]
#[derive(Clone,Copy)]
struct Header{style:i16,rows:i16,length:i32}
#[repr(C)]
pub struct ReadResult{value:i32,pointer:*const u8}
#[unsafe(no_mangle)]
extern "C" fn notex_line_annotation_empty(length:isize)->bool{length==0}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_line_annotation_read(ctx:*const c_void,length:isize,line:isize,query:i32,read:unsafe extern "C" fn(*const c_void,isize)->*const u8)->ReadResult{
 let mut result=ReadResult{value:0,pointer:std::ptr::null()};
 if length==0||line<0||line>=length{return result;}
 let record=unsafe{read(ctx,line)};if record.is_null(){return result;}
 let header=unsafe{record.cast::<Header>().read_unaligned()};
 match query{
  0=>result.value=(header.style==0x100) as i32,
  1=>result.value=header.style as i32,
  2=>result.pointer=record.wrapping_add(std::mem::size_of::<Header>()),
  3=>if header.style==0x100{result.pointer=record.wrapping_add(std::mem::size_of::<Header>()).wrapping_offset(header.length as isize);},
  4=>result.value=header.length,
  5=>result.value=header.rows as i32,
  _=>{},
 }result
}
#[repr(C)]
pub struct Request{line:isize,lines:isize,length:isize,index:isize,count:isize}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_per_line_annotation_next(method:i32,phase:*mut usize,r:*mut Request)->i32{
 let p=unsafe{phase.read()};
 macro_rules! go{($phase:expr,$op:expr)=>{{unsafe{phase.write($phase);}return $op;}}}
 match method{
  0|1=>match p{0=>go!(1,0),1=>{if unsafe{(*r).length}==0{return -1;}
unsafe{(*r).count=(*r).line;}go!(2,1);},2=>go!(3,if method==0{2}else{3}),_=>-1},
  2=>match p{0=>go!(1,0),1=>{if unsafe{(*r).length==0||(*r).line<=0}{return -1;}go!(2,0);},2=>{if unsafe{(*r).line>(*r).length}{return -1;}
unsafe{(*r).index=(*r).line-1;}go!(3,4);},3=>go!(4,5),_=>-1},
  _=>-1,
 }
}

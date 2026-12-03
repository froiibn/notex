//! Adaptive undo-vector controller over native vector allocation/lifetime.
use std::ffi::c_void;
#[repr(C)]
#[derive(Clone,Copy)]
pub struct Width{size:usize,max_value:usize}
#[repr(C)]
pub struct Request{data:*mut u8,length:usize,capacity:usize,width:usize,max_value:usize,index:usize,value:usize,result:usize}
type Call=unsafe extern "C" fn(*mut c_void,i32,*mut Request)->bool;
fn invoke(ctx:*mut c_void,call:Call,op:i32,r:*mut Request)->bool{unsafe{call(ctx,op,r)}}
unsafe extern "C"{
    fn notex_scaled_vector_width(value:usize)->Width;
    fn notex_scaled_vector_read(data:*const u8,width:usize)->usize;
    fn notex_scaled_vector_write(data:*mut u8,width:usize,value:usize);
    fn notex_scaled_vector_widen(data:*mut u8,count:usize,old:usize,new:usize);
}
#[unsafe(no_mangle)]
extern "C" fn notex_scaled_vector_truncate_valid(length:usize,current:usize)->bool{length<=current}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_scaled_vector_control(method:i32,ctx:*mut c_void,call:Call,r:*mut Request)->bool{
    macro_rules! call {($op:expr)=>{if !invoke(ctx,call,$op,r){return false;}}}
    call!(0);
    match method{
        0=>unsafe{(*r).result=(*r).length/(*r).width;},
        1=>unsafe{(*r).result=notex_scaled_vector_read((*r).data.add((*r).index.wrapping_mul((*r).width)),(*r).width);},
        2=>unsafe{
            let value=(*r).value;
            if value>(*r).max_value{
                let wider=notex_scaled_vector_width(value);
                let old=(*r).width;let count=(*r).length/old;
                if count>(*r).capacity/wider.size{call!(4);return false;}
                (*r).result=count.wrapping_mul(wider.size);call!(1);call!(0);
                notex_scaled_vector_widen((*r).data,count,old,wider.size);
                (*r).width=wider.size;(*r).max_value=wider.max_value;call!(2);call!(0);
            }
            notex_scaled_vector_write((*r).data.add((*r).index.wrapping_mul((*r).width)),(*r).width,value);
        },
        3=>unsafe{notex_scaled_vector_write((*r).data.add((*r).index.wrapping_mul((*r).width)),(*r).width,0);},
        4=>{call!(3);},
        5=>{unsafe{(*r).result=(*r).index.wrapping_mul((*r).width);}call!(1);},
        6|7=>unsafe{
            let length=if method==7{((*r).length/(*r).width).wrapping_add(1)}else{(*r).index};
            if length>(*r).capacity/(*r).width{call!(4);return false;}
            (*r).result=length.wrapping_mul((*r).width);call!(1);
        },
        8=>unsafe{(*r).result=(*r).length;},
        _=>return false,
    }
    true
}

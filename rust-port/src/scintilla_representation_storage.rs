//! Representation map metadata, guards and lifetime-preserving lookup policy.
use std::ffi::c_void;
type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,isize,*mut isize)->bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_representation_storage(context:*mut c_void,callback:Callback,kind:u32,bytes:*const u8,length:usize,value_length:usize)->isize{
    let call=|op,first,second|{let mut result=0;unsafe{callback(context,op,first,second,&mut result)}.then_some(result)};
    let run=||->Option<isize>{
        if kind==6{call(16,0,0)?;let counters=call(17,0,0)? as *mut u16;unsafe{counters.write_bytes(0,256)};call(5,0,0)?;call(6,0,0)?;return Some(0);}
        if kind!=4 && length>4{return Some(0);}
        if kind==0&&value_length>200{return Some(0);}
        let first=if length==0{0}else{(unsafe{*bytes}) as isize};
        if kind==5 {if call(2,first,0)?==0{return Some(0);}return call(18,0,0);}
        let key=call(0,0,0)?;
        match kind{
            0=>{
                if call(1,key,0)?!=0{
                    let count=(call(2,first,0)? as u16).wrapping_add(1);call(3,first,count as isize)?;
                    let maximum=call(4,0,0)?;call(5,key.max(maximum),0)?;
                    if key==0x0d0a{call(6,1,0)?;}
                }
            }
            1|2=>{if call(7,key,0)?!=0{if kind==1{call(8,0,0)?;}else{let appearance=call(9,0,0)?;call(10,appearance|0x10,0)?;call(11,0,0)?;}}}
            3=>{
                if call(7,key,0)?!=0{
                    call(12,0,0)?;let count=(call(2,first,0)? as u16).wrapping_sub(1);call(3,first,count as isize)?;
                    if key==call(4,0,0)?&&call(2,first,0)?==0{let next=if call(13,0,0)?!=0{0}else{call(14,0,0)?};call(5,next,0)?;}
                    if key==0x0d0a{call(6,0,0)?;}
                }
            }
            4=>{if key>call(4,0,0)?{return Some(0);}
if call(7,key,0)?!=0{return call(15,0,0);}}
            _=>{}
        }
        Some(0)
    };run().unwrap_or(0)
}

//! Completion notification, IME and popup control flow behind native typed APIs.
use std::ffi::c_void;
#[allow(non_upper_case_globals,dead_code)]
mod message {include!(concat!(env!("OUT_DIR"),"/notex_editor_messages.rs"));}
type Callback=unsafe extern "C" fn(*mut c_void,u32,isize,isize,*mut isize)->bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_base_shell(context:*mut c_void,callback:Callback,kind:u32,first:isize,second:isize)->isize {
    let call=|op,a,b|{let mut result=0;unsafe{callback(context,op,a,b,&mut result)}.then_some(result)};
    let run=||->Option<isize>{
        match kind {
            0=>{let command=match first {10=>message::Undo,11=>message::Redo,12=>message::Cut,13=>message::Copy,14=>message::Paste,15=>message::Clear,16=>message::SelectAll,_=>return Some(0)};call(0,command as isize,0)?;}
            1=>{if first==0{call(0,0,0)?;}else if first==1{call(1,0,0)?;}}
            2=>{let mut index=0;while index<call(0,0,0)?{let position=call(1,index,0)?;call(2,index,position.wrapping_add(first))?;index+=1;}}
            3=>{
                if first<call(0,0,0)?||first>call(1,0,0)?{return Some(0);}
                call(2,first,0)?;let mut index=0;
                while index<call(3,0,0)?{let position=call(4,index,0)?;call(5,position.wrapping_sub(second),second)?;index+=1;}
            }
            4=>{let mode=call(0,0,0)?;return Some((mode==1||(mode==2&&call(1,0,0)?==0)) as isize);}
            5=>{
                if call(0,0,0)?!=0 {
                    let writable=call(1,0,0)?==0;call(2,0,0)?;
                    let undo=writable&&call(3,0,0)?!=0;call(6,0,undo as isize)?;
                    let redo=writable&&call(4,0,0)?!=0;call(6,1,redo as isize)?;
                    call(6,2,1)?;
                    let cut=writable&&call(5,0,0)?==0;call(6,3,cut as isize)?;
                    let copy=call(5,0,0)?==0;call(6,4,copy as isize)?;
                    let paste=writable&&call(7,0,0)?!=0;call(6,5,paste as isize)?;
                    let delete=writable&&call(5,0,0)?==0;call(6,6,delete as isize)?;
                    call(6,2,1)?;call(6,7,1)?;call(8,0,0)?;
                }
            }
            6=>{call(0,0,0)?;call(1,0,0)?;call(2,0,0)?;}
            7..=9=>{call(0,0,0)?;call(1,0,0)?;}
            10=>{
                let item=call(0,0,0)?;if item != -1{call(1,item,0)?;}
                let position=call(2,0,0)?.wrapping_sub(call(3,0,0)?);call(4,position,0)?;
            }
            11=>{
                if call(0,0,0)?==0 {let start=call(1,0,0)?;call(2,start,first)?;}else{call(3,first,0)?;}
            }
            12=>{if call(0,0,0)?==0{call(1,0,0)?;}return call(2,0,0);}
            _=>{}
        }
        Some(0)
    };run().unwrap_or(0)
}

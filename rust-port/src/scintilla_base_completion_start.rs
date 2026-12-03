//! Completion list single-choice and popup geometry/state transitions.
use std::ffi::{c_void,c_char,CStr};
#[derive(Clone,Copy,Default)]
#[repr(C)]
struct Value{integer:isize,left:f64,top:f64,right:f64,bottom:f64}
type Callback=unsafe extern "C" fn(*mut c_void,u32,Value,*mut Value)->bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_base_completion_start(context:*mut c_void,callback:Callback,entered:isize,list:*const c_char){
    let call=|op,value|{let mut result=Value::default();unsafe{callback(context,op,value,&mut result)}.then_some(result)};
    let empty=Value::default();let integer=|integer|Value{integer,..empty};
    let run=||->Option<()>{
        call(0,empty)?;
        if call(1,empty)?.integer!=0&&call(2,empty)?.integer==0&&!list.is_null(){
            let separator=call(3,empty)?.integer as u8;
            // End each Rust borrow before invoking native code, which may reenter.
            let length=unsafe{CStr::from_ptr(list)}.to_bytes().len();
            let mut single=separator!=0;
            for index in 0..length{if unsafe{*list.add(index)} as u8==separator{single=false;break;}}
            if single {
                let type_separator=call(4,empty)?.integer as u8;
                let mut choice_length=length;
                for index in 0..length{if unsafe{*list.add(index)} as u8==type_separator{choice_length=index;break;}}
                call(5,integer(choice_length as isize))?;
                let insensitive=call(6,empty)?.integer!=0;
                call(if insensitive{7}else{8},empty)?;
                let first=call(9,empty)?.integer.wrapping_sub(entered);
                call(10,empty)?;call(11,integer(first))?;call(12,empty)?;
                return Some(());
            }
        }
        call(13,empty)?;
        let line_height=if call(14,empty)?.integer!=32{call(15,empty)?.integer}else{call(16,empty)?.integer};
        call(17,integer(line_height))?;
        let client=call(18,empty)?;
        let mut point=call(19,empty)?;
        let mut bounds=call(20,point)?;
        if bounds.bottom-bounds.top==0.0{bounds=client;}
        let dimensions=call(21,empty)?;
        let mut height=dimensions.top as i32;
        let mut width=dimensions.integer as i32;
        if point.left>=client.right-width as f64 {
            let offset=call(22,empty)?.integer as i32;
            let position=(offset as f64+point.left-client.right+width as f64) as i32;
            call(23,integer(position as isize))?;call(24,empty)?;point=call(25,empty)?;
        }
        if call(26,empty)?.integer!=0{let origin=call(27,empty)?;point.left+=origin.left;point.top+=origin.top;}
        let mut rectangle=empty;
        rectangle.left=point.left-call(28,empty)?.left;
        if point.top>=bounds.bottom-height as f64&&point.top>=(bounds.bottom+bounds.top)/2.0 {
            rectangle.top=point.top-height as f64;
            if rectangle.top<bounds.top{height=height.wrapping_sub((bounds.top-rectangle.top) as i32);rectangle.top=bounds.top;}
        }else{rectangle.top=point.top+call(16,empty)?.integer as f64;}
        rectangle.right=rectangle.left+width as f64;
        rectangle.bottom=(rectangle.top as i32).wrapping_add(height).min(bounds.bottom as i32) as f64;
        call(29,rectangle)?;call(30,empty)?;
        let average=call(31,empty)?.left as i32;
        call(32,integer(average as isize))?;call(33,empty)?;
        static EMPTY:[u8;1]=[0];
        let actual_list=if list.is_null(){EMPTY.as_ptr().cast::<c_char>()}else{list};
        call(34,integer(actual_list as isize))?;
        let mut desired=call(35,empty)?;
        let allocated=(desired.bottom-desired.top) as i32;
        width=width.max((desired.right-desired.left) as i32);
        let maximum=call(36,empty)?.integer as i32;
        if maximum!=0{width=width.min(average.wrapping_mul(maximum));}
        desired.left=point.left-call(28,empty)?.left;
        desired.right=desired.left+width as f64;
        let row=call(16,empty)?.integer as i32;
        if point.top+row as f64>=bounds.bottom-allocated as f64&&point.top+(row/2) as f64>=(bounds.bottom+bounds.top)/2.0{desired.top=point.top-allocated as f64;}
        else{desired.top=point.top+row as f64;}
        desired.bottom=desired.top+allocated as f64;
        call(29,desired)?;call(37,empty)?;
        if entered!=0{call(38,empty)?;}
        Some(())
    };let _=run();
}

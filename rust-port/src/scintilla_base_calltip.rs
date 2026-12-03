//! Call-tip style selection, popup placement and display sequencing.
use std::ffi::c_void;
#[repr(C)]
struct BaseDefaults {popup:i32,list_type:i32,list_width:i32,multiple:i32}
#[unsafe(no_mangle)]
extern "C" fn notex_base_defaults()->BaseDefaults {BaseDefaults{popup:1,list_type:0,list_width:0,multiple:0}}
#[derive(Clone,Copy,Default)]
#[repr(C)]
struct Value {left:f64,top:f64,right:f64,bottom:f64}
type Callback=unsafe extern "C" fn(*mut c_void,u32,i32,Value,*mut Value)->bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_base_calltip(context:*mut c_void,callback:Callback,x:f64,y:f64) {
    let call=|op,index,value|{let mut result=Value::default();unsafe{callback(context,op,index,value,&mut result)}.then_some(result)};
    let empty=Value::default();
    let run=||->Option<()> {
        call(0,0,empty)?;
        let style=if call(1,0,empty)?.left!=0.0{38}else{32};
        call(2,style,empty)?;
        if call(1,0,empty)?.left!=0.0{call(3,0,empty)?;}
        let mut point=Value{left:x,top:y,..empty};
        if call(4,0,empty)?.left!=0.0 {let origin=call(5,0,empty)?;point.left+=origin.left;point.top+=origin.top;}
        call(6,0,empty)?;
        let mut rectangle=call(7,0,point)?;
        let client=call(8,0,empty)?;
        let height=rectangle.bottom-rectangle.top;
        let offset=(call(9,0,empty)?.left as i32).wrapping_add(height as i32) as f64;
        if rectangle.bottom>client.bottom&&height<client.bottom-client.top{rectangle.top-=offset;rectangle.bottom-=offset;}
        if rectangle.top<client.top&&rectangle.bottom-rectangle.top<client.bottom-client.top{rectangle.top+=offset;rectangle.bottom+=offset;}
        call(10,0,rectangle)?;call(11,0,rectangle)?;call(12,0,empty)?;call(13,0,empty)?;
        Some(())
    };let _=run();
}

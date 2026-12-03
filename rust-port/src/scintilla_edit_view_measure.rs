//! EditView segment measurement and bidirectional font/representation policy.
use std::ffi::c_void;
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Value { integer: isize, real: f64, data: *mut c_void, length: usize }
type Call=unsafe extern "C" fn(*mut c_void,u32,usize,*mut Value)->bool;
unsafe fn invoke(c:*mut c_void,f:Call,op:u32,index:usize,mut v:Value)->Result<Value,()>{
    if unsafe{f(c,op,index,&mut v)}{Ok(v)}else{Err(())}
}
unsafe fn get(c:*mut c_void,f:Call,op:u32,index:usize)->Result<Value,()>{unsafe{invoke(c,f,op,index,Value::default())}}
unsafe fn measure(c:*mut c_void,f:Call,unicode:bool,multi:bool)->Result<(),()>{
    let mut measured=[0.0f64;300];
    loop {
        let claimed=unsafe{get(c,f,0,0)}?;
        if claimed.integer as usize>=claimed.length {break;}
        let segment=unsafe{get(c,f,11,claimed.integer as usize)}?;
        let positions=segment.data.cast::<f32>();
        let length=segment.length;
        let visible=unsafe{get(c,f,1,0)}?.integer!=0;
        let kind=if visible {
            if unsafe{get(c,f,2,0)}?.integer!=0 {0}
            else if length==1 && unsafe{get(c,f,3,0)}?.integer==b' ' as isize {
                unsafe{*positions= get(c,f,4,0)?.real as f32};continue;
            }else{1}
        }else if unsafe{get(c,f,5,0)}?.length!=0 {2}else{continue;};
        if kind==1 {
            unsafe{invoke(c,f,6,kind,Value{integer:unicode as isize,real:multi as u8 as f64,data:measured.as_mut_ptr().cast(),length})}?;
            unsafe{*positions=measured[0] as f32};
            for index in 1..length {unsafe{*positions.add(index)=(measured[index]-measured[index-1])as f32};}
        }else{
            let mut width=0.0f32;
            if kind==2 || unsafe{get(c,f,3,0)}?.integer!=b'\t' as isize || unsafe{get(c,f,7,0)}?.integer==2 {
                if kind==0 {width=unsafe{get(c,f,8,0)}?.real as f32;}
                if kind==2 || width<=0.0 {
                    unsafe{invoke(c,f,6,kind,Value{integer:1,real:multi as u8 as f64,data:measured.as_mut_ptr().cast(),length})}?;
                    let representation=unsafe{get(c,f,9,kind)}?;
                    // Native representation strings have a nonempty, <=300 byte contract.
                    if representation.length==0 || representation.length>measured.len(){return Err(());}
                    width=measured[representation.length-1]as f32;
                    if kind==0 && representation.integer!=0 {width+=unsafe{get(c,f,10,0)}?.real as f32;}
                }
            }
            unsafe{*positions=width};
            for index in 1..length {unsafe{*positions.add(index)=0.0};}
        }
    }
    Ok(())
}
unsafe fn bidi(c:*mut c_void,f:Call)->Result<(),()>{
    if unsafe{get(c,f,20,0)}?.integer!=0 && unsafe{get(c,f,21,0)}?.integer>=0 {
        unsafe{get(c,f,22,0)}?;
        let mut index=0;
        while index<unsafe{get(c,f,21,0)}?.integer {
            unsafe{get(c,f,23,index as usize)}?;index+=1;
        }
        let length=unsafe{get(c,f,21,0)}?.integer;
        unsafe{get(c,f,24,length as usize)}?;
        let mut index=0;
        while index<unsafe{get(c,f,21,0)}?.integer {
            let width=unsafe{get(c,f,25,index as usize)}?.integer;
            let repr=unsafe{invoke(c,f,26,index as usize,Value{integer:width,..Value::default()})}?;
            unsafe{invoke(c,f,27,index as usize,Value::default())}?;
            if repr.integer!=0 && (unsafe{get(c,f,28,index as usize)}?.integer!=b'\t' as isize || unsafe{get(c,f,7,0)}?.integer==2) {
                let value=unsafe{invoke(c,f,29,index as usize,Value{integer:index+width,..Value::default()})}?;
                unsafe{invoke(c,f,27,index as usize,value)}?;
            }
            if width>1 {for _ in 1..width {index+=1;unsafe{invoke(c,f,27,index as usize,Value::default())}?;}}
            index+=1;
        }
        let length=unsafe{get(c,f,21,0)}?.integer;
        unsafe{invoke(c,f,27,length as usize,Value::default())}?;
    }else{unsafe{get(c,f,30,0)}?;}
    Ok(())
}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_measure(c:*mut c_void,f:Call,unicode:bool,multi:bool)->bool{unsafe{measure(c,f,unicode,multi)}.is_ok()}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_edit_view_bidi(c:*mut c_void,f:Call)->bool{unsafe{bidi(c,f)}.is_ok()}

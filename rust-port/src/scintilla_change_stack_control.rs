//! Change-stack and counted-edition policies over native vector storage.
use std::ffi::c_void;
#[repr(C)]
#[derive(Clone,Copy,Default)]
pub struct Span{start:isize,length:isize,edition:i32,count:i32,direction:i32}
#[repr(C)]
#[derive(Clone,Copy,Default)]
pub struct Edition{edition:i32,count:i32}
#[repr(C)]
pub struct Request{steps:*mut i32,steps_len:usize,spans:*mut Span,spans_len:usize,span:Span,edition:Edition,result:i32}
type Call=unsafe extern "C" fn(*mut c_void,i32,*mut Request)->bool;
fn invoke(ctx:*mut c_void,call:Call,op:i32,r:*mut Request)->bool{unsafe{call(ctx,op,r)}}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_change_stack_control(method:i32,ctx:*mut c_void,call:Call,r:*mut Request)->bool{
    macro_rules! call {($op:expr)=>{if !invoke(ctx,call,$op,r){return false;}}}
    call!(0);
    match method{
        0=>{call!(1);call!(2);},
        1=>{call!(3);},
        2=>unsafe{
            let step=(*r).steps.add((*r).steps_len-1);step.write(step.read().wrapping_add((*r).edition.count));
            let last=if (*r).spans_len==0{None}else{Some((*r).spans.add((*r).spans_len-1).read())};
            if !last.is_some_and(|s|s.direction==1&&s.start==(*r).span.start&&s.length==0&&s.edition==(*r).edition.edition){
                (*r).span=Span{start:(*r).span.start,length:0,edition:(*r).edition.edition,count:(*r).edition.count,direction:1};call!(4);
            }else{
                let p=(*r).spans.add((*r).spans_len-1);(*p).count=(*p).count.wrapping_add((*r).edition.count);
            }
        },
        3=>unsafe{let p=(*r).steps.add((*r).steps_len-1);p.write(p.read().wrapping_add(1));(*r).span.count=1;(*r).span.direction=0;call!(4);},
        4=>unsafe{(*r).result=(*r).steps.add((*r).steps_len-1).read();call!(5);},
        5=>unsafe{
            let p=(*r).spans.add((*r).spans_len-1);let mut span=p.read();let remove=(*r).result.min(span.count);
            if span.count==remove{call!(6);}else{(*p).count=(*p).count.wrapping_sub(remove);span.count=remove;}
            (*r).span=span;
        },
        6=>unsafe{for i in 0..(*r).spans_len{let p=(*r).spans.add(i);if (*p).edition==3{(*p).edition=2;}}},
        7=>unsafe{
            let mut a=0i32;for i in 0..(*r).steps_len{a=a.wrapping_add((*r).steps.add(i).read());}
            let mut b=0i32;for i in 0..(*r).spans_len{b=b.wrapping_add((*(*r).spans.add(i)).count);}
            (*r).result=(a==b) as i32;
        },
        _=>return false,
    }true
}

#[repr(C)]
pub struct EditionRequest{data:*mut Edition,len:usize,value:Edition,count:i32}
type EditionCall=unsafe extern "C" fn(*mut c_void,i32,*mut EditionRequest)->bool;
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_change_edition_control(method:i32,ctx:*mut c_void,call:EditionCall,r:*mut EditionRequest)->bool{
    let invoke=|op|unsafe{call(ctx,op,r)};
    if !invoke(0){return false;}
    if method==0{
        unsafe{
            if (*r).len==0||(*(*r).data.add((*r).len-1)).edition!=(*r).value.edition{if !invoke(1){return false;}}
            else{let p=(*r).data.add((*r).len-1);(*p).count=(*p).count.wrapping_add((*r).value.count);}
        }
    }else{
        let count=if method==1{1}else{unsafe{(*r).count}};
        for _ in 0..count{
            unsafe{let p=(*r).data.add((*r).len-1);if (*p).count==1{if !invoke(2){return false;}
if !invoke(0){return false;}}else{(*p).count=(*p).count.wrapping_sub(1);}}
        }
    }true
}

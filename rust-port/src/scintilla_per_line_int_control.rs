//! Fold-level and line-state mutation/query continuations.
#[repr(C)]
pub struct Request{line:isize,lines:isize,size_new:isize,storage_len:isize,argument:i32,value:i32,result:i32,index:isize,count:isize}
#[unsafe(no_mangle)]
unsafe extern "C" fn notex_per_line_int_next(method:i32,phase:*mut usize,r:*mut Request)->i32{
 loop{
  let p=unsafe{phase.read()};
  macro_rules! go{($next:expr,$op:expr)=>{{unsafe{phase.write($next);}return $op;}}}
  macro_rules! next{($next:expr)=>{unsafe{phase.write($next);}}}
  match method{
   0|1=>match p{
    0=>go!(1,0),1=>{if unsafe{(*r).storage_len}==0{return -1;}go!(2,0);},
    2=>{if unsafe{(*r).line<(*r).storage_len}{unsafe{(*r).index=(*r).line;}go!(3,1);}
unsafe{(*r).value=0x400;}next!(3);},
    3=>{unsafe{(*r).count=(*r).lines;}go!(4,if method==0{2}else{3});},_=>return -1,
   },
   2=>match p{0=>go!(1,0),1=>{unsafe{(*r).line=(*r).storage_len;(*r).count=(*r).size_new.wrapping_sub((*r).storage_len);(*r).value=0x400;}go!(2,3);},_=>return -1},
   3=>match p{
    0=>{unsafe{(*r).result=(*r).argument;}if unsafe{(*r).line<0||(*r).line>=(*r).lines}{return -1;}go!(1,0);},
    1=>{if unsafe{(*r).storage_len}==0{unsafe{(*r).count=(*r).lines.wrapping_add(1);}go!(2,7);}next!(2);},
    2=>{unsafe{(*r).index=(*r).line;}go!(3,1);},
    3=>{unsafe{(*r).result=(*r).value;}go!(4,6);},_=>return -1,
   },
   4=>match p{
    0=>{unsafe{(*r).result=0x400;}if unsafe{(*r).line}<0{return -1;}go!(1,0);},
    1=>{if unsafe{(*r).line>=(*r).storage_len}{return -1;}
unsafe{(*r).index=(*r).line;}go!(2,1);},
    2=>{unsafe{(*r).result=(*r).value;}return -1;},_=>return -1,
   },
   5|6=>match p{
    0=>go!(1,0),1=>{if unsafe{(*r).storage_len}==0{return -1;}
unsafe{(*r).count=(*r).line;}go!(2,4);},
    2=>go!(3,0),3=>{if unsafe{(*r).line<(*r).storage_len}{unsafe{(*r).index=(*r).line;}go!(4,1);}
unsafe{(*r).value=0;}next!(4);},
    4=>{unsafe{(*r).count=(*r).lines;}go!(5,if method==5{2}else{3});},_=>return -1,
   },
   7=>match p{0=>go!(1,0),1 if unsafe{(*r).storage_len>(*r).line}=> {go!(2,5)},_=>return -1},
   8=>match p{
    0=>{unsafe{(*r).result=(*r).argument;}if unsafe{(*r).line<0||(*r).line>=(*r).lines}{return -1;}
unsafe{(*r).count=(*r).lines.wrapping_add(1);}go!(1,4);},
    1=>{unsafe{(*r).index=(*r).line;}go!(2,1);},2=>{unsafe{(*r).result=(*r).value;}go!(3,6);},_=>return -1,
   },
   9=>match p{0=>{if unsafe{(*r).line}<0{unsafe{(*r).result=0;}return -1;}
unsafe{(*r).count=(*r).line.wrapping_add(1);}go!(1,4);},1=>{unsafe{(*r).index=(*r).line;}go!(2,1);},2=>{unsafe{(*r).result=(*r).value;}return -1;},_=>return -1},
   _=>return -1,
  }
 }
}

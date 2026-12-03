//! Application-generated Find feedback honours the global mute preference.
#[link(name="user32")]unsafe extern "system"{fn MessageBeep(kind:u32)->i32;}
pub fn feedback(muted:bool,text:&str,error:bool){dispatch(muted,text,error,||{unsafe{MessageBeep(u32::MAX)};});}
fn dispatch(muted:bool,text:&str,error:bool,play:impl FnOnce()){
    if !muted&&(error||matches!(text,"No match found."|"No matches")||text.starts_with("Continued from ")){play();}
}
#[cfg(test)]mod tests{use super::*;#[test]fn mute_suppresses_errors_not_found_and_wrap_without_suppressing_success_flow(){let sounds=std::cell::Cell::new(0);let play=||sounds.set(sounds.get()+1);for text in ["No match found.","No matches","Continued from the start of the document."]{dispatch(true,text,false,play);dispatch(false,text,false,play);}dispatch(true,"Invalid regular expression",true,play);assert_eq!(sounds.get(),3);dispatch(false,"Invalid regular expression",true,play);dispatch(false,"Match found.",false,play);dispatch(false,"3 matches in2documents",false,play);assert_eq!(sounds.get(),4);}}

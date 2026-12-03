//! Ctrl-double-click delimiter selection with literal UTF-8 delimiters. Searching
//! stays in Scintilla so whole-document mode does not allocate the document.
use std::ops::Range;
use windows_sys::Win32::{Foundation::HWND,UI::WindowsAndMessaging::SendMessageW};
fn send(w:HWND,m:u32,a:usize,b:isize)->isize{unsafe{SendMessageW(w,m,a,b)}}
pub fn select(window:HWND,x:isize,y:isize)->bool{
    select_position(window,send(window,2023,x as usize,y))
}
pub fn select_position(window:HWND,position:isize)->bool{
    let settings=super::with_current(|s|(s.delimiter_open.clone(),s.delimiter_close.clone(),s.delimiter_multiline));
    let caret=if position<0{send(window,2008,0,0)}else{position};if caret<0{return false;}let caret=caret as usize;let length=send(window,2006,0,0).max(0)as usize;
    let (lower,upper)=if settings.2{(0,length)}else{let line=send(window,2166,caret,0).max(0)as usize;(send(window,2167,line,0).max(0)as usize,send(window,2136,line,0).max(0)as usize)};
    let start=send(window,2191,0,0);let end=send(window,2193,0,0);let flags=send(window,2199,0,0);send(window,2198,4,0);
    let result=pair(lower..upper,caret,&settings.0,&settings.1,|needle,a,b|{send(window,2686,a,b as isize);if send(window,2197,needle.len(),needle.as_ptr()as isize)<0{None}else{Some(send(window,2191,0,0)as usize..send(window,2193,0,0)as usize)}},|pos|pos>0&&send(window,2007,pos-1,0)==isize::from(b'\\'));
    send(window,2686,start as usize,end);send(window,2198,flags as usize,0);
    if let Some(range)=result{send(window,2160,range.start,range.end as isize);true}else{false}
}
fn pair(scope:Range<usize>,caret:usize,open:&str,close:&str,mut find:impl FnMut(&str,usize,usize)->Option<Range<usize>>,mut escaped:impl FnMut(usize)->bool)->Option<Range<usize>>{
    if open.is_empty()||close.is_empty()||caret<scope.start||caret>scope.end{return None;}
    let mut at=caret;let mut depth=0usize;let left=loop{
        let a=find(open,at,scope.start)?;
        if open==close{
            if open=="\""&&escaped(a.start){at=a.start;continue;}break a;
        }
        let b=find(close,at,scope.start);
        if let Some(b)=b.filter(|b|b.start>a.start){depth=depth.checked_add(1)?;at=b.start;}else{if depth==0{break a;}depth-=1;at=a.start;}
        if at<=scope.start{return None;}
    };
    at=caret.max(left.end);depth=0;
    let right=loop{
        let b=find(close,at,scope.end)?;
        if open==close{if close=="\""&&escaped(b.start){at=b.end;continue;}break b;}
        let a=find(open,at,scope.end);
        if let Some(a)=a.filter(|a|a.start<b.start){depth=depth.checked_add(1)?;at=a.end;}else{if depth==0{break b;}depth-=1;at=b.end;}
        if at>=scope.end{return None;}
    };
    (left.end<=right.start).then_some(left.end..right.start)
}
#[cfg(test)]mod tests{use super::*;fn at(s:&str,p:usize,a:&str,b:&str)->Option<Range<usize>>{pair(0..s.len(),p,a,b,|n,a,b|{if a<=b{s[a..b].find(n).map(|i|a+i..a+i+n.len())}else{s[b..a].rfind(n).map(|i|b+i..b+i+n.len())}},|p|p>0&&s.as_bytes()[p-1]==b'\\')}
#[test]fn nested_pairs_select_innermost_and_support_supplementary_unicode(){let s="(outer (inner) end)";assert_eq!(at(s,10,"(",")").map(|r|&s[r]),Some("inner"));let s="🙂자료 💗안녕💗 끝🙂";let p=s.find("안녕").unwrap()+3;assert_eq!(at(s,p,"💗","💗").map(|r|&s[r]),Some("안녕"));}
#[test]fn quoted_escapes_and_missing_pairs_preserve_selection(){let s="\"a\\\"b\"";assert_eq!(at(s,4,"\"","\"").map(|r|&s[r]),Some("a\\\"b"));assert!(at("(missing",4,"(",")").is_none());}}

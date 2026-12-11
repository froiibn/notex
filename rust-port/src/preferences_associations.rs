//! Per-user Open With registrations. Windows UserChoice/default associations
//! remain under the user's control; only this installation's values are changed.
use std::{collections::BTreeSet,ffi::OsStr,io,os::windows::ffi::OsStrExt,path::Path,ptr::{null,null_mut}};
use windows_sys::Win32::{Foundation::ERROR_FILE_NOT_FOUND,System::Registry::*,UI::Shell::{SHChangeNotify,SHCNE_ASSOCCHANGED,SHCNF_IDLIST}};
const PROGID:&str="notex.TextDocument";
fn wide(s:impl AsRef<OsStr>)->Vec<u16>{s.as_ref().encode_wide().chain(Some(0)).collect()}
fn checked(s:u32)->io::Result<()>{if s==0{Ok(())}else{Err(io::Error::from_raw_os_error(s as i32))}}
struct Key(HKEY);impl Drop for Key{fn drop(&mut self){unsafe{RegCloseKey(self.0)};}}
fn key(root:HKEY,path:&str)->io::Result<Key>{let mut result=null_mut();checked(unsafe{RegCreateKeyExW(root,wide(path).as_ptr(),0,null(),REG_OPTION_NON_VOLATILE,KEY_READ|KEY_WRITE,null(),&raw mut result,null_mut())})?;Ok(Key(result))}
#[derive(Clone)]struct Value{kind:u32,bytes:Vec<u8>}
fn read(root:HKEY,path:&str,name:&str)->io::Result<Option<Value>>{
    let mut kind=0;let mut length=0;let path=wide(path);let name=wide(name);
    let status=unsafe{RegGetValueW(root,path.as_ptr(),name.as_ptr(),RRF_RT_ANY,&raw mut kind,null_mut(),&raw mut length)};
    if status==ERROR_FILE_NOT_FOUND{return Ok(None);}checked(status)?;
    if length>65536{return Err(io::Error::new(io::ErrorKind::InvalidData,"Association value exceeds its limit."));}
    let mut bytes=vec![0u8;length as usize];checked(unsafe{RegGetValueW(root,path.as_ptr(),name.as_ptr(),RRF_RT_ANY,&raw mut kind,bytes.as_mut_ptr().cast(),&raw mut length)})?;bytes.truncate(length as usize);Ok(Some(Value{kind,bytes}))
}
// Windows paths ignore case, and the executable was named notex.exe before it
// became NoteX.exe; a command naming the same path in either spelling is ours.
fn same_command(left:&[u8],right:&[u8])->bool{
    let units=|bytes:&[u8]|bytes.as_chunks::<2>().0.iter().map(|pair|u16::from_le_bytes(*pair)).collect::<Vec<_>>();
    left.len()==right.len()&&String::from_utf16_lossy(&units(left)).to_lowercase()==String::from_utf16_lossy(&units(right)).to_lowercase()
}
fn text(value:&str)->Value{Value{kind:REG_SZ,bytes:wide(value).into_iter().flat_map(u16::to_le_bytes).collect()}}
fn write(root:HKEY,path:&str,name:&str,value:Option<&Value>)->io::Result<()>{let k=key(root,path)?;let name=wide(name);match value{Some(v)=>checked(unsafe{RegSetValueExW(k.0,name.as_ptr(),0,v.kind,v.bytes.as_ptr(),v.bytes.len()as u32)}),None=>{let status=unsafe{RegDeleteValueW(k.0,name.as_ptr())};if status==ERROR_FILE_NOT_FOUND{Ok(())}else{checked(status)}}}}
fn extensions(text:&str)->BTreeSet<String>{text.split_whitespace().map(|s|format!(".{}",s.trim_start_matches('.').to_ascii_lowercase())).collect()}
struct Change{path:String,name:String,previous:Option<Value>,after:Option<Value>}
pub struct Update{root:HKEY,changes:Vec<Change>,committed:bool}
impl Update{
    pub fn apply(previous:&str,current:&str)->io::Result<Self>{let executable=std::env::current_exe()?;Self::at(HKEY_CURRENT_USER,&executable,previous,current)}
    fn at(root:HKEY,executable:&Path,previous:&str,current:&str)->io::Result<Self>{
        let before=extensions(previous);let after=extensions(current);let mut result=Self{root,changes:Vec::new(),committed:false};
        if before==after{return Ok(result);}
        let command=format!("\"{}\" -- \"%1\"",executable.display());let command_path=format!(r"Software\Classes\{PROGID}\shell\open\command");
        if let Some(existing)=read(root,&command_path,"")?&& (existing.kind!=REG_SZ||!same_command(&existing.bytes,&text(&command).bytes)){return Err(io::Error::new(io::ErrorKind::AlreadyExists,"Another installation owns the NoteX association. Its registration was preserved."));}
        if !after.is_empty(){result.change(command_path,"".into(),Some(text(&command)))?;result.change(format!(r"Software\Classes\{PROGID}"),"".into(),Some(text("NoteX text document")))?;}
        for extension in before.union(&after){
            let path=format!(r"Software\Classes\{extension}\OpenWithProgids");
            result.change(path,PROGID.into(),after.contains(extension).then_some(Value{kind:REG_NONE,bytes:Vec::new()}))?;
        }
        Ok(result)
    }
    fn change(&mut self,path:String,name:String,after:Option<Value>)->io::Result<()>{let previous=read(self.root,&path,&name)?;write(self.root,&path,&name,after.as_ref())?;self.changes.push(Change{path,name,previous,after});Ok(())}
    pub fn commit(mut self){self.committed=true;unsafe{SHChangeNotify(SHCNE_ASSOCCHANGED as i32,SHCNF_IDLIST,null(),null());}}
}
impl Drop for Update{fn drop(&mut self){if self.committed{return;}for c in self.changes.iter().rev(){let current=read(self.root,&c.path,&c.name).ok().flatten();let equal=match(&current,&c.after){(None,None)=>true,(Some(a),Some(b))=>a.kind==b.kind&&a.bytes==b.bytes,_=>false};if equal{let _=write(self.root,&c.path,&c.name,c.previous.as_ref());}}}}
#[cfg(test)]mod tests{use super::*;#[test]fn private_hive_preserves_default_and_rejects_other_installation(){let path=format!(r"Software\notex-preferences-assoc-test-{}",std::process::id());let root=key(HKEY_CURRENT_USER,&path).unwrap();write(root.0,r"Software\Classes\.rs","",Some(&text("Other.Default"))).unwrap();let exe=Path::new(r"C:\notex\notex.exe");Update::at(root.0,exe,"","rs txt").unwrap().commit();assert_eq!(read(root.0,r"Software\Classes\.rs","").unwrap().unwrap().bytes,text("Other.Default").bytes);assert!(read(root.0,r"Software\Classes\.rs\OpenWithProgids",PROGID).unwrap().is_some());assert!(Update::at(root.0,Path::new(r"D:\other.exe"),"rs txt","txt").is_err());{let _rollback=Update::at(root.0,exe,"rs txt","txt").unwrap();assert!(read(root.0,r"Software\Classes\.rs\OpenWithProgids",PROGID).unwrap().is_none());}assert!(read(root.0,r"Software\Classes\.rs\OpenWithProgids",PROGID).unwrap().is_some());drop(root);unsafe{RegDeleteTreeW(HKEY_CURRENT_USER,wide(path).as_ptr());}}}

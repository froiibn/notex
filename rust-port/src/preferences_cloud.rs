//! Profile relocation preserves the source and publishes the startup pointer last.
use std::{fs,io,path::{Path,PathBuf}};
const POINTER:&str="cloud-profile.json";
const MAX_BYTES:u64=32*1024*1024;
#[derive(Default)]pub struct Migration{created:Vec<(PathBuf,crate::document::SaveTarget)>,pointer:Option<(PathBuf,Option<Vec<u8>>,crate::document::SaveTarget)>,committed:bool}
impl Migration{
    pub fn prepare(source:&Path,destination:&str)->io::Result<Self>{
        let mut plan=Self::default();
        if destination.is_empty(){return Ok(plan);}
        let destination=Path::new(destination);
        if !destination.is_absolute()||!destination.is_dir(){return Err(io::Error::new(io::ErrorKind::InvalidInput,"The cloud profile must be an existing absolute folder."));}
        let source=fs::canonicalize(source)?;let destination=fs::canonicalize(destination)?;
        if source==destination{return Ok(plan);}
        if destination.starts_with(&source)||source.starts_with(&destination){return Err(io::Error::new(io::ErrorKind::InvalidInput,"The cloud folder and profile must not contain one another."));}
        let mut pending=Vec::new();collect(&source,&source,&destination,&mut pending)?;
        // Check all destinations before making the first change. Existing
        // different settings are never silently overwritten or merged.
        for(path,bytes)in &pending{match fs::read(path){Ok(current)if current!=*bytes=>return Err(io::Error::new(io::ErrorKind::AlreadyExists,format!("{} contains different settings. Choose an empty cloud folder.",path.display()))),Ok(_)=>{},Err(e)if e.kind()==io::ErrorKind::NotFound=>{},Err(e)=>return Err(e)}}
        for(path,bytes)in pending{
            if path.exists(){continue;}
            if let Some(parent)=path.parent(){fs::create_dir_all(parent)?;}
            let receipt=super::file_io::create(&path,&bytes)?;
            plan.created.push((path,receipt));
        }
        Ok(plan)
    }
    pub fn publish(&mut self,source:&Path,destination:&str)->io::Result<()>{
        let path=source.join(POINTER);let original=match fs::read(&path){Ok(value)=>Some(value),Err(e)if e.kind()==io::ErrorKind::NotFound=>None,Err(e)=>return Err(e)};
        let value=serde_json::to_vec_pretty(destination)?;
        let approval=crate::document::SaveTarget::capture(&path)?;
        let receipt=crate::document::save_bytes_with_receipt(&path,&value,Some(&approval))?;
        self.pointer=Some((path,original,receipt));Ok(())
    }
    pub fn commit(mut self){self.committed=true;}
}
impl Drop for Migration{fn drop(&mut self){if self.committed{return;}
if let Some((path,original,receipt))=&self.pointer{if let Some(original)=original{let _=crate::document::save_bytes(path,original,Some(receipt));}else{let _=super::file_io::delete(path,receipt);}}for(path,receipt)in self.created.iter().rev(){let _=super::file_io::delete(path,receipt);}}}

fn collect(root:&Path,current:&Path,destination:&Path,files:&mut Vec<(PathBuf,Vec<u8>)>)->io::Result<()>{
    for entry in fs::read_dir(current)?{let entry=entry?;let path=entry.path();let metadata=fs::symlink_metadata(&path)?;
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes()&0x400!=0{continue;} // do not traverse reparse points
        let relative=path.strip_prefix(root).map_err(io::Error::other)?;let name=entry.file_name();let name=name.to_string_lossy();
        if metadata.is_dir(){if current!=root||["themes","userDefineLangs","functionList","autoCompletion"].contains(&name.as_ref()){collect(root,&path,destination,files)?;}continue;}
        if !metadata.is_file()||name==POINTER||name.starts_with("session")||name.ends_with("-recovery.json"){continue;}
        let extension=path.extension().and_then(|s|s.to_str()).unwrap_or("");
        if !["json","xml","txt"].iter().any(|value|extension.eq_ignore_ascii_case(value)){continue;}
        if metadata.len()>MAX_BYTES||files.len()>=8192{return Err(io::Error::new(io::ErrorKind::InvalidData,"The cloud profile exceeds its settings copy limit."));}
        files.push((destination.join(relative),fs::read(path)?));
    }Ok(())
}
/// Startup calls this only after explicit command-line/environment profiles have
/// been resolved. Malformed or unavailable cloud pointers retain the local profile.
pub fn resolve(base:&Path)->PathBuf{
    let path=base.join(POINTER);if !path.exists(){let choice=base.join("cloud").join("choice");if fs::metadata(&choice).is_ok_and(|m|m.len()<=65536)&& let Ok(value)=fs::read_to_string(choice){let path=PathBuf::from(value.trim_end_matches(['\r','\n']));if path.is_absolute()&&path.is_dir(){return path;}}return base.into();}
if fs::metadata(&path).map_or(true,|m|m.len()>65536){return base.into();}
    let Some(value)=fs::read(path).ok().and_then(|b|serde_json::from_slice::<String>(&b).ok())else{return base.into()};
    let destination=PathBuf::from(value);if destination.is_absolute()&&destination.is_dir(){destination}else{base.into()}
}
#[cfg(test)]mod tests{use super::*;#[test]fn relocation_keeps_source_and_rolls_back_unpublished_copy(){let root=std::env::temp_dir().join(format!("notex-cloud-{}",std::process::id()));let _=fs::remove_dir_all(&root);let source=root.join("source");let target=root.join("target");fs::create_dir_all(&source).unwrap();fs::create_dir_all(&target).unwrap();fs::write(source.join("editor-settings.json"),b"settings").unwrap();fs::write(source.join("plugin.dll"),b"not settings").unwrap();{let _migration=Migration::prepare(&source,target.to_str().unwrap()).unwrap();assert_eq!(fs::read(target.join("editor-settings.json")).unwrap(),b"settings");assert!(!target.join("plugin.dll").exists());}assert!(!target.join("editor-settings.json").exists());assert!(source.join("editor-settings.json").exists());fs::write(target.join("editor-settings.json"),b"other").unwrap();assert!(Migration::prepare(&source,target.to_str().unwrap()).is_err());assert_eq!(fs::read(target.join("editor-settings.json")).unwrap(),b"other");fs::remove_dir_all(root).unwrap();}}


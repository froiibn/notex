//! Captured auxiliary preference files, committed together or restored on failure.
use std::{collections::BTreeMap, fs::{self, File, OpenOptions}, io::{self, Read},
    os::windows::fs::OpenOptionsExt, path::{Path, PathBuf}};
use serde_json::Value;
use crate::document::{self, SaveTarget};

const MAX_BYTES:u64=8*1024*1024;
#[derive(Clone)]struct Entry { original:Option<Vec<u8>>, approval:Vec<u8>, initial:Value, value:Value }
#[derive(Clone,Default)]pub struct Files { profile:PathBuf, entries:BTreeMap<String,Entry> }

impl Files {
    pub fn capture(locale:&crate::localization::Locale)->io::Result<Self>{
        let profile=crate::identity::profile_dir().ok_or_else(||io::Error::other("No profile is available."))?;
        fs::create_dir_all(&profile)?;
        let mut files=Self{profile,entries:BTreeMap::new()};
        for name in ["locale.json","file-dialog-settings.json","recent.json","date-time.json","internet-search.json","url-schemes.txt","preferences-extra.json","finder-settings.json","edge-settings.json"]{
            let path=files.profile.join(name);let original=read(&path)?;let approval=SaveTarget::capture(&path)?.snapshot()?;
            let value=if name=="url-schemes.txt"{Value::from(crate::url_scheme_settings::load(Some(&files.profile))?)}
                else if name=="preferences-extra.json"{let known=serde_json::to_value(super::extra::Settings::read(&files.profile)?)?;let mut value=original.as_deref().map(serde_json::from_slice).transpose()?.unwrap_or_else(||serde_json::json!({}));super::extra::json::overlay(&mut value,known);value}
                else if let Some(bytes)=&original{serde_json::from_slice(bytes)?}
                else{match name{
                    "locale.json"=>Value::from(locale.id),
                    "file-dialog-settings.json"=>crate::file_dialog_settings::preference_values(&files.profile)?,
                    "recent.json"=>crate::recent::preference_values(&files.profile)?,
                    "edge-settings.json"=>crate::edge_guides::Settings::preference_values(&files.profile)?,
                    "finder-settings.json"=>crate::search::result_groups_ui::preference_values(&files.profile)?,
                    "date-time.json"=>crate::date_time::preference_values(&files.profile)?,
                    "internet-search.json"=>crate::internet_search::preference_values(&files.profile)?,
                    _=>unreachable!(),
                }};
            files.entries.insert(name.into(),Entry{original,approval,initial:value.clone(),value});
        }
        Ok(files)
    }
    pub fn get(&self,name:&str)->io::Result<&Value>{self.entries.get(name).map(|e|&e.value).ok_or_else(||io::Error::other("Unknown Preferences file."))}
    pub fn get_mut(&mut self,name:&str)->io::Result<&mut Value>{self.entries.get_mut(name).map(|e|&mut e.value).ok_or_else(||io::Error::other("Unknown Preferences file."))}
    pub fn changed(&self)->bool{self.entries.values().any(|e|e.initial!=e.value)}
    pub fn locale(&self)->Option<&'static crate::localization::Locale>{self.get("locale.json").ok()?.as_str().and_then(crate::localization::find)}

    pub fn save(&self)->io::Result<()> {
        if !self.changed(){return Ok(());}
        let _lock=OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(self.profile.join("preferences-files.lock"))?;
        let changed:Vec<_>=self.entries.iter().filter(|(_,e)|e.initial!=e.value).collect();
        // Check every original before changing any file. Each atomic save also
        // checks captured identity/metadata, including replacement by equal bytes.
        for(name,entry)in &changed{
            let path=self.profile.join(name);
            if read(&path)?!=entry.original{return Err(io::Error::other(format!("{name} changed while Preferences was open.")));}
            SaveTarget::from_snapshot(&entry.approval)?.lock(&path)?;
        }
        let mut completed:Vec<(&String,&Entry,SaveTarget)>=Vec::new();
        let result=(||->io::Result<()>{
            for(name,entry)in changed{
                let path=self.profile.join(name);
                let bytes=if name=="url-schemes.txt"{entry.value.as_str().unwrap_or_default().as_bytes().to_vec()}else{serde_json::to_vec_pretty(&entry.value)?};
                let receipt=document::save_bytes_with_receipt(&path,&bytes,Some(&SaveTarget::from_snapshot(&entry.approval)?))?;
                completed.push((name,entry,receipt));
            }
            let entry=self.entries.get("preferences-extra.json").ok_or_else(||io::Error::other("Missing supplemental preferences."))?;
            let before:super::extra::Settings=serde_json::from_value(entry.initial.clone())?;
            let after:super::extra::Settings=serde_json::from_value(entry.value.clone())?;
            let associations=super::extra::associations::Update::apply(&before.registered_extensions,&after.registered_extensions)?;
            let mut migration=if before.cloud_directory!=after.cloud_directory {Some(super::extra::cloud::Migration::prepare(&self.profile,&after.cloud_directory)?)}else{None};
            if let Some(migration)=&mut migration {
                let anchor=crate::identity::profile_anchor().unwrap_or_else(||self.profile.clone());
                migration.publish(&anchor,&after.cloud_directory)?;
            }
            if let Some(migration)=migration {migration.commit();}
            associations.commit();Ok(())
        })();
        if let Err(error)=result {
            let mut failures=Vec::new();
            for(name,prior,after)in completed.into_iter().rev(){
                let destination=self.profile.join(name);
                let restore=match &prior.original{Some(original)=>document::save_bytes(&destination,original,Some(&after)),None=>super::extra::file_io::delete(&destination,&after)};
                if let Err(failure)=restore{failures.push(format!("{name}: {failure}"));}
            }
            return if failures.is_empty(){Err(error)}else{Err(io::Error::other(format!("{error}. Preference rollback failed: {}",failures.join("; "))))};
        }

        super::extra::invalidate();crate::search::result_groups_ui::reload_preferences()?;Ok(())
    }
}

fn read(path:&Path)->io::Result<Option<Vec<u8>>>{
    let file=match File::open(path){Ok(file)=>file,Err(e)if e.kind()==io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e)};
    let mut bytes=Vec::new();file.take(MAX_BYTES+1).read_to_end(&mut bytes)?;
    if bytes.len() as u64>MAX_BYTES{return Err(io::Error::new(io::ErrorKind::InvalidData,"A preference file exceeds its size limit."));}
    Ok(Some(bytes))
}

#[cfg(test)]mod tests{
    use super::*;
    fn entry(path:&Path,initial:Value,value:Value)->Entry{Entry{original:read(path).unwrap(),approval:SaveTarget::capture(path).unwrap().snapshot().unwrap(),initial,value}}
    #[test]fn failed_cloud_publish_restores_all_prior_files_and_removes_only_created_files(){
        let root=std::env::temp_dir().join(format!("notex-pref-rollback-{}",std::process::id()));let _=fs::remove_dir_all(&root);let profile=root.join("profile");let cloud=root.join("cloud");fs::create_dir_all(&profile).unwrap();fs::create_dir_all(&cloud).unwrap();
        fs::write(profile.join("a.json"),br#"{"before":1}"#).unwrap();fs::write(cloud.join("a.json"),b"foreign").unwrap();let before=super::super::extra::Settings::default();let mut after=before.clone();after.cloud_directory=cloud.to_str().unwrap().into();
        let mut files=Files{profile:profile.clone(),entries:BTreeMap::new()};
        files.entries.insert("a.json".into(),entry(&profile.join("a.json"),serde_json::json!({"before":1}),serde_json::json!({"after":2})));
        files.entries.insert("b.json".into(),entry(&profile.join("b.json"),Value::Null,serde_json::json!({"new":true})));
        files.entries.insert("preferences-extra.json".into(),entry(&profile.join("preferences-extra.json"),serde_json::to_value(before).unwrap(),serde_json::to_value(after).unwrap()));
        assert!(files.save().is_err());assert_eq!(fs::read(profile.join("a.json")).unwrap(),br#"{"before":1}"#);assert!(!profile.join("b.json").exists());assert!(!profile.join("preferences-extra.json").exists());assert_eq!(fs::read(cloud.join("a.json")).unwrap(),b"foreign");fs::remove_dir_all(root).unwrap();
    }
    #[test]fn concurrent_identity_replacement_is_rejected_before_any_write(){
        let root=std::env::temp_dir().join(format!("notex-pref-preflight-{}",std::process::id()));let _=fs::remove_dir_all(&root);fs::create_dir_all(&root).unwrap();let path=root.join("a.json");fs::write(&path,b"1").unwrap();let mut files=Files{profile:root.clone(),entries:BTreeMap::new()};files.entries.insert("a.json".into(),entry(&path,Value::from(1),Value::from(2)));fs::rename(&path,root.join("old.json")).unwrap();fs::write(&path,b"1").unwrap();assert!(files.save().is_err());assert_eq!(fs::read(path).unwrap(),b"1");fs::remove_dir_all(root).unwrap();
    }
}

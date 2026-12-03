//! Explicit typed bindings for the original Preferences controls.
use serde::Deserialize;
use serde_json::Value;
use std::{io, sync::OnceLock};

#[derive(Clone, Debug, Deserialize)]
pub struct Page { pub tag:String, pub title:String, pub fields:Vec<Field> }
#[derive(Clone, Debug, Deserialize)]
pub struct Field {
    pub id:u16,
    pub controls:Vec<String>,
    pub label:String,
    pub target:String,
    pub path:String,
    pub kind:String,
    #[serde(default)]pub invert:bool,
    #[serde(default)]pub min:i64,
    #[serde(default="maximum")]pub max:i64,
    #[serde(default)]pub choices:Vec<Choice>,
    #[serde(default)]pub default:Value,
}
#[derive(Clone,Debug,Deserialize)]pub struct Choice {pub label:String,pub value:Value}
fn maximum()->i64{32767}
pub fn pages()->&'static[Page]{static PAGES:OnceLock<Vec<Page>>=OnceLock::new();PAGES.get_or_init(||serde_json::from_str(include_str!("preferences_catalog.json")).inspect(|pages:&Vec<Page>|{assert!(pages.iter().flat_map(|page|&page.fields).all(|field|!field.controls.is_empty()),"original control mappings must not be empty");}).expect("validated bundled Preferences catalog"))}

pub fn value<'a>(object:&'a Value,path:&str)->Option<&'a Value>{if path.is_empty(){Some(object)}else{object.pointer(path)}}
pub fn put(object:&mut Value,path:&str,value:Value)->io::Result<()>{
    if path.is_empty(){*object=value;return Ok(());}
    let segments:Vec<_>=path.trim_start_matches('/').split('/').collect();let mut current=object;
    for segment in &segments[..segments.len()-1]{
        if current.is_array(){current=current.get_mut(segment.parse::<usize>().map_err(invalid)?).ok_or_else(||invalid("Preference array index is missing"))?;}
        else{if !current.is_object(){*current=Value::Object(Default::default());}current=current.as_object_mut().unwrap().entry(segment.to_string()).or_insert_with(||Value::Object(Default::default()));}
    }
    let last=segments.last().unwrap();
    if let Some(array)=current.as_array_mut(){let index=last.parse::<usize>().map_err(invalid)?;let slot=array.get_mut(index).ok_or_else(||invalid("Preference array index is missing"))?;*slot=value;}
    else{if !current.is_object(){*current=Value::Object(Default::default());}current.as_object_mut().unwrap().insert(last.to_string(),value);}
    Ok(())
}
pub fn invalid(value:impl std::fmt::Display)->io::Error{io::Error::new(io::ErrorKind::InvalidInput,value.to_string())}

impl Field {
    pub fn display(&self,value:&Value)->String{
        if self.kind=="columns"{return value.as_array().map(|v|v.iter().map(Value::to_string).collect::<Vec<_>>().join(" ")).unwrap_or_default();}
        if self.kind=="pair"{return value.as_array().map(|p|p.iter().filter_map(Value::as_str).collect()).unwrap_or_default();}
        if self.kind=="path"{return value.as_array().map(|p|String::from_utf16_lossy(&p.iter().filter_map(|n|n.as_u64().and_then(|n|u16::try_from(n).ok())).collect::<Vec<_>>())).unwrap_or_default();}
        if self.kind=="colour"{return format!("{:06X}",value.as_u64().unwrap_or(0));}
        if let Some(choice)=self.choices.iter().find(|c|c.value==*value){return choice.label.clone();}
        match value{Value::Bool(v)=>if *v^self.invert{"On"}else{"Off"}.into(),Value::String(s)=>s.clone(),Value::Null=>String::new(),_=>value.to_string()}
    }
    pub fn parse(&self,text:&str)->io::Result<Value>{
        let text=if matches!(self.kind.as_str(),"number"|"colour"){text.trim()}else{text};
        match self.kind.as_str(){
            "columns"=>{let mut columns=Vec::new();for token in text.split_whitespace(){let number=token.parse::<u16>().ok().filter(|n|*n>0&&*n<=8192).ok_or_else(||invalid("Enter space-separated columns from 1 to 8192."))?;columns.push(number);}Ok(serde_json::to_value(columns)?)},
            "number"=>{let number=text.parse::<i64>().map_err(|_|invalid(format!("{} must be a number.",self.label)))?;if !(self.min..=self.max).contains(&number){return Err(invalid(format!("{} must be between {} and {}.",self.label,self.min,self.max)));}Ok(Value::from(number))},
            "colour"=>u32::from_str_radix(text.trim_start_matches('#'),16).ok().filter(|&n|n<=0xffffff).map(Value::from).ok_or_else(||invalid("Enter six hexadecimal RGB digits.")),
            "pair"=>{let chars:Vec<_>=text.chars().collect();if chars.is_empty(){Ok(Value::Null)}else if chars.len()==2&&chars.iter().all(|c|!c.is_control()){Ok(serde_json::json!([chars[0].to_string(),chars[1].to_string()]))}else{Err(invalid("Enter two printable characters or leave this pair empty."))}},
            "path"=>{if text.is_empty(){return Ok(Value::Null);}
if text.encode_utf16().count()>32767||text.contains('\0'){return Err(invalid("The directory path is invalid."));}Ok(serde_json::to_value(text.encode_utf16().collect::<Vec<_>>())?)},
            "optional" if text.is_empty()=>Ok(Value::Null),
            _=>{if text.contains('\0')||text.encode_utf16().count()>self.max as usize{return Err(invalid(format!("{} is too long or contains an invalid character.",self.label)));}Ok(Value::String(text.to_owned()))},
        }
    }
}

#[cfg(test)]mod tests{
 use super::*;
 #[test]fn catalog_has_unique_bindings_and_required_original_pages(){let pages=pages();assert_eq!(pages.len(),24);let mut keys=std::collections::HashSet::new();for page in pages{for field in &page.fields{assert!(keys.insert((&page.tag,&field.target,&field.path)),"duplicate {} {}",page.tag,field.path);assert!(!field.controls.is_empty());}}for tag in ["Global","FileAssoc","Print","Performance","Scintillas2"]{assert!(pages.iter().any(|p|p.tag==tag));}}
 #[test]fn typed_fields_preserve_supplementary_pairs_and_native_paths(){let field=Field{id:1,controls:vec!["test".into()],label:"pair".into(),target:"editor".into(),path:String::new(),kind:"pair".into(),invert:false,min:0,max:32767,choices:vec![],default:Value::Null};assert_eq!(field.parse("🙂🙃").unwrap(),serde_json::json!(["🙂","🙃"]));assert!(field.parse("abc").is_err());let mut field=field;field.kind="path".into();let value=field.parse("C:\\자료\\🙂").unwrap();assert_eq!(field.display(&value),"C:\\자료\\🙂");}
 #[test]fn nested_array_updates_do_not_overwrite_siblings(){let mut value=serde_json::json!({"print":{"header":["a","b","c"]},"unknown":7});put(&mut value,"/print/header/1",Value::from("중간")).unwrap();assert_eq!(value,serde_json::json!({"print":{"header":["a","중간","c"]},"unknown":7}));}
}

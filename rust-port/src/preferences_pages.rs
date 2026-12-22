//! Typed category/property controls. All values remain in the parent draft.
use crate::ui_text::tr;
use std::borrow::Cow;
use std::{cell::RefCell, io, path::PathBuf, ptr::null};
use serde_json::Value;
use windows_sys::{core::w,Win32::{Foundation::HWND,System::LibraryLoader::GetModuleHandleW,UI::WindowsAndMessaging::*}};
use crate::{editor::Editor,editor_settings::Settings as EditorSettings,localization::Locale,
    prompt::{Input,InputValue,prompt_localized},recovery_settings::Settings as Recovery};
use super::{catalog::{self,Field},extra,files::Files};

const DWLP_USER:i32=(2*std::mem::size_of::<isize>())as i32;
const CATEGORY:i32=1450;
const VALUES:i32=1451;
const EDIT:i32=1452;
const HELP:i32=1453;

#[derive(Clone)]
pub struct Draft {
    pub editor:EditorSettings,
    pub recovery:Recovery,
    pub default_udl:Option<String>,
    pub extra:extra::Settings,
    pub files:Files,
    pub open_style_configurator:bool,
}
impl Draft {
    pub fn load(editor:EditorSettings,recovery:Recovery,default_udl:Option<String>,locale:&Locale)->io::Result<Self>{
        Ok(Self{editor,recovery,default_udl,extra:extra::Settings::load()?,files:Files::capture(locale)?,open_style_configurator:false})
    }
    pub fn finish(mut self)->io::Result<Self>{
        self.extra.validate()?;
        self.recovery.validate_preferences()?;
        let date=self.files.get("date-time.json")?.get("format").and_then(Value::as_str).unwrap_or_default();
        if !crate::date_time::valid(date){return Err(catalog::invalid("Enter a nonempty date/time format without control characters (maximum 128 characters)."));}
        extra::json::overlay(self.files.get_mut("preferences-extra.json")?,serde_json::to_value(&self.extra)?);
        crate::url_links::validate_schemes(self.files.get("url-schemes.txt")?.as_str().unwrap_or_default())?;
        let search=self.files.get("internet-search.json")?;
        if search.get("choice").and_then(Value::as_u64)==Some(0){
            let template=search.get("custom").and_then(Value::as_str).unwrap_or_default();
            if !crate::internet_search::web_template(template){
                return Err(catalog::invalid("Enter an HTTP/HTTPS search URL containing $(CURRENT_WORD)."));
            }
        }
        let directory=self.files.get("file-dialog-settings.json")?;
        if directory.get("policy").and_then(Value::as_str)==Some("fixed"){
            let text=directory.get("fixed").and_then(Value::as_array).map(|units|String::from_utf16_lossy(&units.iter().filter_map(|v|v.as_u64().and_then(|n|u16::try_from(n).ok())).collect::<Vec<_>>())).unwrap_or_default();
            let path=PathBuf::from(text);
            if !path.is_absolute()||!path.is_dir(){return Err(catalog::invalid("The fixed open/save directory must be an existing absolute folder."));}
        }
        Ok(self)
    }
    fn get(&self,field:&Field)->io::Result<Value>{
        let object=match field.target.as_str(){"editor"=>serde_json::to_value(self.editor)?,"recovery"=>serde_json::to_value(&self.recovery)?,"extra"=>serde_json::to_value(&self.extra)?,target=>return Ok(catalog::value(self.files.get(target)?,&field.path).cloned().unwrap_or_else(||field.default.clone()))};
        Ok(catalog::value(&object,&field.path).cloned().unwrap_or_else(||field.default.clone()))
    }
    fn put(&mut self,field:&Field,value:Value)->io::Result<()>{
        match field.target.as_str(){
            "editor"=>{let mut object=serde_json::to_value(self.editor)?;catalog::put(&mut object,&field.path,value)?;self.editor=serde_json::from_value(object)?;},
            "recovery"=>{let mut object=serde_json::to_value(&self.recovery)?;catalog::put(&mut object,&field.path,value)?;self.recovery=serde_json::from_value(object)?;},
            "extra"=>{let mut object=serde_json::to_value(&self.extra)?;catalog::put(&mut object,&field.path,value)?;self.extra=serde_json::from_value(object)?;},
            file=>catalog::put(self.files.get_mut(file)?,&field.path,value)?,
        }
        Ok(())
    }
}

struct Dialog {
    draft:Draft, category:usize, locale:&'static Locale,
    languages:Vec<(i16,String)>, result:Option<Draft>,
}
pub fn show(owner:HWND,draft:Draft,languages:&[(i16,&str)],locale:&'static Locale)->io::Result<Option<Draft>>{
    let state=RefCell::new(Dialog{draft,category:0,locale,languages:languages.iter().map(|(id,n)|(*id,(*n).to_owned())).collect(),result:None});
    let template=template(locale);
    let code=unsafe{DialogBoxIndirectParamW(GetModuleHandleW(null()),template.as_ptr().cast(),owner,Some(proc),(&raw const state)as isize)};
    if code==-1{return Err(io::Error::last_os_error());}Ok(state.into_inner().result)
}

fn common(locale:&Locale)->(&'static str,&'static str,&'static str,&'static str){match locale.id{
    "korean"=>("확인","취소","편집…","도움말"),_=>("OK","Cancel","Edit…","Help"),
}}
fn label<'a>(locale:&Locale,page:&catalog::Page,field:&'a Field)->Cow<'a,str>{
    if field.kind=="style_configurator"{return match locale.id{"korean"=>"환경설정을 적용하고 스타일 설정 열기…",_=>&field.label}.into();}
    let translated=locale.dialog_label(&format!("Preference/{}",page.tag),field.id,"");
    if translated.is_empty(){tr(&field.label)}else{translated.into()}
}
fn title<'a>(locale:&Locale,page:&'a catalog::Page)->&'a str{
    let translated=locale.dialog_label(&format!("Preference/{}",page.tag),0,"");
    if translated.is_empty(){&page.title}else{translated}
}
// Catalog captions use Win32 access-key escapes, while list/combo items are
// literal data. Decode captions only; preference values and paths stay intact.
fn list_label(caption:&str)->String{
    let mut plain=String::with_capacity(caption.len());
    let mut chars=caption.chars();
    while let Some(ch)=chars.next(){
        if ch=='&'{if let Some(ch)=chars.next(){plain.push(ch);}}
        else{plain.push(ch);}
    }
    plain
}
fn property_row(caption:&str,value:&str)->String{format!("{}\t{}",list_label(caption),value)}
/// A value with a fixed set of names is shown translated; a text of the user is not.
fn shown(field:&Field,value:String)->String{
    if field.kind=="bool"||!field.choices.is_empty(){tr(&value).into_owned()}else{value}
}
fn refresh(window:HWND,dialog:&Dialog){
    super::send(window,VALUES,LB_RESETCONTENT,0,0);
    for field in &catalog::pages()[dialog.category].fields{
        let display=match field.target.as_str(){"special"|"help"=>String::from("…"),_=>dialog.draft.get(field).map(|v|shown(field,field.display(&v))).unwrap_or_else(|e|e.to_string())};
        let text=super::wide(&property_row(&label(dialog.locale,&catalog::pages()[dialog.category],field),&display));
        super::send(window,VALUES,LB_ADDSTRING,0,text.as_ptr()as isize);
    }
    super::send(window,VALUES,LB_SETCURSEL,0,0);
}
fn choose(owner:HWND,locale:&Locale,caption:&str,prompt:&str,names:&[String],selected:usize)->io::Result<Option<usize>>{
    let (yes,no,_,_)=common(locale);
    Ok(match prompt_localized(owner,caption,prompt,Input::Select{names,selected},32767,locale.rtl,yes,no)?{Some(InputValue::Selection(i))=>Some(i),_=>None})
}
fn text(owner:HWND,locale:&Locale,caption:&str,prompt:&str,initial:&str,limit:usize)->io::Result<Option<String>>{
    let (yes,no,_,_)=common(locale);
    Ok(match prompt_localized(owner,caption,prompt,Input::Text{initial,numeric:false},limit,locale.rtl,yes,no)?{Some(InputValue::Text(s))=>Some(s),_=>None})
}

fn edit(window:HWND,dialog:&mut Dialog,field:&Field)->io::Result<()>{
    let page=&catalog::pages()[dialog.category];let heading=title(dialog.locale,page);let prompt=&*label(dialog.locale,page,field);
    match field.kind.as_str(){
        "help"=>{let message=match field.path.as_str(){
            "/updates"=>"Automatic update checks require an official release server. No server is configured. Signed manual updates remain available.",
            "/print_variables"=>"Use $(FULL_CURRENT_PATH), $(FILE_NAME), $(NAME_PART), $(EXT_PART), $(CURRENT_PRINTING_PAGE), $(SHORT_DATE), $(LONG_DATE), and $(TIME) in any header/footer field. Text is preserved literally for unknown variables.",
            "/snapshot_directory"=>"Session snapshots are stored inside the current profile's backup directory. A custom document backup directory is configured separately.",
            _=>"Nonprinting characters can display their Unicode abbreviation or codepoint. Tab, Return and Backspace remain usable when control-character typing is disabled.",
        };let message=super::wide(message);unsafe{crate::confirmation::message_box(window,message.as_ptr(),w!("Preferences"),MB_OK|MB_ICONINFORMATION|if dialog.locale.rtl{MB_RTLREADING|MB_RIGHT}else{0});}return Ok(());},
        "style_configurator"=>{dialog.draft.open_style_configurator=true;return Ok(());},
        "reset_dark"=>{dialog.draft.extra.dark_colours=extra::Settings::default().dark_colours;return Ok(());},
        "locale"=>{
            let locales=crate::localization::locales();let names:Vec<_>=locales.iter().map(|l|l.name.to_owned()).collect();let current=dialog.draft.files.locale().unwrap_or(dialog.locale);
            if let Some(index)=choose(window,dialog.locale,heading,prompt,&names,locales.iter().position(|l|l.id==current.id).unwrap_or(0))?{*dialog.draft.files.get_mut("locale.json")?=Value::from(locales[index].id);}
            return Ok(());
        },
        "encoding"=>{let values=super::encoding_choices();let names=values.iter().map(|v|v.label().to_owned()).collect::<Vec<_>>();if let Some(i)=choose(window,dialog.locale,heading,prompt,&names,values.iter().position(|v|*v==dialog.draft.editor.new_document.encoding).unwrap_or(0))?{dialog.draft.editor.new_document.encoding=values[i];}return Ok(());},
        "language"=>{let names=dialog.languages.iter().map(|(_,s)|s.clone()).collect::<Vec<_>>();let selected=dialog.languages.iter().position(|(id,name)|*id==dialog.draft.editor.new_document.language_id&&(*id!=super::UDL_ID||dialog.draft.default_udl.as_ref()==Some(name))).unwrap_or(0);if let Some(i)=choose(window,dialog.locale,heading,prompt,&names,selected)?{let(id,name)=&dialog.languages[i];dialog.draft.editor.new_document.language_id= *id;dialog.draft.default_udl=(*id==super::UDL_ID).then(||name.clone());}return Ok(());},
        "languages"=>{let languages=Editor::supported_languages().filter(|(id,_)|crate::legacy_settings::LanguageMenu::is_managed(id)).collect::<Vec<_>>();loop{let names=languages.iter().map(|(id,name)|format!("[{}] {name}",if dialog.draft.editor.language_menu.includes(id){"✓"}else{" "})).collect::<Vec<_>>();let Some(i)=choose(window,dialog.locale,heading,prompt,&names,0)?else{break};let id=languages[i].0;let included=dialog.draft.editor.language_menu.includes(id);dialog.draft.editor.language_menu.set_included(id,!included);}return Ok(());},
        "indentation"=>return indentation(window,dialog),
        "directory"=>{let initial=dialog.draft.recovery.backup_directory().map(|p|p.to_string_lossy().into_owned()).unwrap_or_default();if let Some(path)=text(window,dialog.locale,heading,prompt,&initial,32767)?{let path=(!path.is_empty()).then(||PathBuf::from(path));dialog.draft.recovery.set_backup_directory(path.as_deref())?;}return Ok(());},
        _=>{},
    }
    let initial=dialog.draft.get(field)?;
    let next=if field.kind=="bool"{
        let names=match dialog.locale.id{"korean"=>["끄기","켜기"],_=>["Off","On"]}.map(String::from);
        choose(window,dialog.locale,heading,prompt,&names,usize::from(initial.as_bool().unwrap_or_default()^field.invert))?.map(|i|Value::Bool((i!=0)^field.invert))
    }else if !field.choices.is_empty(){
        let names=field.choices.iter().map(|c|tr(&c.label).into_owned()).collect::<Vec<_>>();choose(window,dialog.locale,heading,prompt,&names,field.choices.iter().position(|c|c.value==initial).unwrap_or(0))?.map(|i|field.choices[i].value.clone())
    }else{
        text(window,dialog.locale,heading,prompt,&field.display(&initial),field.max.max(1)as usize)?.map(|s|field.parse(&s)).transpose()?
    };
    if let Some(value)=next{dialog.draft.put(field,value)?;}Ok(())
}

fn indentation(window:HWND,dialog:&mut Dialog)->io::Result<()>{
    let languages=Editor::supported_languages().collect::<Vec<_>>();let names=languages.iter().map(|(_,n)|(*n).to_owned()).collect::<Vec<_>>();
    let Some(index)=choose(window,dialog.locale,"Indentation","Language",&names,0)?else{return Ok(())};let id=languages[index].0;
    let current=dialog.draft.extra.indentation.get(id).copied();
    let Some(mode)=choose(window,dialog.locale,"Indentation","Use global defaults for this language",&["Use default","Custom settings"].map(|name|tr(name).into_owned()),usize::from(current.is_some()))?else{return Ok(())};
    if mode==0{dialog.draft.extra.indentation.remove(id);dialog.draft.extra.indentation_default.insert(id.into());return Ok(());}
    let current=current.unwrap_or(extra::Indentation{width:dialog.draft.editor.tab_width,spaces:dialog.draft.editor.insert_spaces,backspace:dialog.draft.editor.backspace_unindent});
    let Some(width)=text(window,dialog.locale,"Indentation","Tab width (1–32)",&current.width.to_string(),2)?else{return Ok(())};
    let width=width.parse::<u8>().ok().filter(|n|(1..=32).contains(n)).ok_or_else(||catalog::invalid("Tab width must be between 1 and 32."))?;
    let Some(spaces)=choose(window,dialog.locale,"Indentation","Indentation characters",&["Tab","Spaces"].map(|name|tr(name).into_owned()),usize::from(current.spaces))?else{return Ok(())};
    let Some(backspace)=choose(window,dialog.locale,"Indentation","Backspace unindents",&["Off".into(),"On".into()],usize::from(current.backspace))?else{return Ok(())};
    dialog.draft.extra.indentation_default.remove(id);
    dialog.draft.extra.indentation.insert(id.into(),extra::Indentation{width,spaces:spaces!=0,backspace:backspace!=0});Ok(())
}

unsafe extern "system" fn proc(window:HWND,message:u32,wparam:usize,lparam:isize)->isize{
    if message==WM_INITDIALOG{unsafe{SetWindowLongPtrW(window,DWLP_USER,lparam);}
        let state=unsafe{&*(lparam as *const RefCell<Dialog>)};let dialog=state.borrow();
        for page in catalog::pages(){let text=super::wide(title(dialog.locale,page));super::send(window,CATEGORY,CB_ADDSTRING,0,text.as_ptr()as isize);}
        super::send(window,CATEGORY,CB_SETCURSEL,0,0);let tabs=[210i32];super::send(window,VALUES,LB_SETTABSTOPS,1,tabs.as_ptr()as isize);refresh(window,&dialog);crate::dark_mode::style_dialog(window);return 1;
    }
    let pointer=unsafe{GetWindowLongPtrW(window,DWLP_USER)}as *const RefCell<Dialog>;
    if pointer.is_null(){return 0;}let state=unsafe{&*pointer};
    if message==WM_CLOSE{unsafe{EndDialog(window,0);}return 1;}
    if message!=WM_COMMAND{return 0;}let command=(wparam&0xffff)as i32;let notify=(wparam>>16)as u32;
    let result=match command{
        CATEGORY if notify==CBN_SELCHANGE=>{let mut d=state.borrow_mut();d.category=super::send(window,CATEGORY,CB_GETCURSEL,0,0).max(0)as usize;refresh(window,&d);Ok(())},
        EDIT|HELP=>{let mut d=state.borrow_mut();let index=super::send(window,VALUES,LB_GETCURSEL,0,0);let Some(field)=catalog::pages()[d.category].fields.get(index as usize)else{return 1};let field=field.clone();let result=edit(window,&mut d,&field);if result.is_ok()&&d.draft.open_style_configurator{match d.draft.clone().finish(){Ok(draft)=>{d.result=Some(draft);unsafe{EndDialog(window,1);}Ok(())},Err(e)=>{d.draft.open_style_configurator=false;Err(e)}}}else{refresh(window,&d);result}},
        VALUES if notify==LBN_DBLCLK=>{unsafe{SendMessageW(window,WM_COMMAND,EDIT as usize,0);}Ok(())},
        IDOK=>{let draft=state.borrow().draft.clone().finish();match draft{Ok(draft)=>{state.borrow_mut().result=Some(draft);unsafe{EndDialog(window,1);}Ok(())},Err(e)=>Err(e)}},
        IDCANCEL=>{unsafe{EndDialog(window,0);}Ok(())},
        _=>return 0,
    };
    if let Err(e)=result{let text=super::wide(&e.to_string());unsafe{crate::confirmation::message_box(window,text.as_ptr(),w!("Preferences"),MB_OK|MB_ICONERROR);}}1
}

fn template(locale:&Locale)->Vec<u32>{
    use crate::dialog_layout::*;
    const SIZE:[u16;2]=[470,298];
    let(yes,no,edit,help)=common(locale);
    let width=SIZE[0]-2*MARGIN;let commands=command_top(SIZE[1]);
    let list=TAB_STOP|WS_BORDER|WS_VSCROLL|WS_HSCROLL|LBS_NOTIFY as u32|LBS_USETABSTOPS as u32;
    let buttons=command_row(SIZE,&[64,64]);
    // The default action here edits the selected value; OK and Cancel close the dialog.
    let controls=[(CATEGORY,[MARGIN,MARGIN,width,180],DROP_LIST,COMBO_BOX,""),
        (VALUES,[MARGIN,MARGIN+FIELD_HEIGHT+GAP,width,commands-SECTION-MARGIN-FIELD_HEIGHT-GAP],list,LIST_BOX,""),
        (self::EDIT,[MARGIN,commands,64,BUTTON_HEIGHT],DEFAULT_PUSH,BUTTON,edit),(HELP,[MARGIN+64+GAP,commands,64,BUTTON_HEIGHT],PUSH,BUTTON,help),
        (IDOK,buttons[0],PUSH,BUTTON,yes),(IDCANCEL,buttons[1],PUSH,BUTTON,no)];
    super::build_dialog_template(locale.dialog_label("Preference",0,"Preferences"),SIZE,&controls,locale.rtl)
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn localized_property_captions_hide_access_keys_without_changing_values(){
        assert_eq!(property_row("&Hide (use Alt or F10 key to toggle)","Off"),"Hide (use Alt or F10 key to toggle)\tOff");
        assert_eq!(property_row("Hide &right shortcuts ＋ ▼ ✕","On"),"Hide right shortcuts ＋ ▼ ✕\tOn");
        assert_eq!(property_row("Hi&de","Off"),"Hide\tOff");
        assert_eq!(property_row("검색(&S)","C:\\R&D\\a&&b.txt"),"검색(S)\tC:\\R&D\\a&&b.txt");
        assert_eq!(property_row("Search && Replace","A&B"),"Search & Replace\tA&B");
        assert_eq!(list_label("A&&&B"),"A&B");
        assert_eq!(list_label("末尾&"),"末尾");
    }
    #[test]fn all_typed_control_paths_and_choices_match_the_runtime_models(){
        let editor=serde_json::to_value(EditorSettings::default()).unwrap();let recovery=serde_json::to_value(Recovery::default()).unwrap();let extra=serde_json::to_value(extra::Settings::default()).unwrap();
        for page in catalog::pages(){for field in &page.fields{let model=match field.target.as_str(){"editor"=>&editor,"recovery"=>&recovery,"extra"=>&extra,_=>continue};assert!(catalog::value(model,&field.path).is_some(),"{} {} missing",page.tag,field.path);for choice in &field.choices{let mut value=model.clone();catalog::put(&mut value,&field.path,choice.value.clone()).unwrap();let valid=match field.target.as_str(){"editor"=>serde_json::from_value::<EditorSettings>(value).map(|_|()),"recovery"=>serde_json::from_value::<Recovery>(value).map(|_|()),_=>serde_json::from_value::<extra::Settings>(value).map(|_|())};assert!(valid.is_ok(),"{} {} {:?}: {:?}",page.tag,field.path,choice.value,valid);}}}
    }
}

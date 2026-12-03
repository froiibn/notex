use std::{fs,path::Path};
pub fn postprocess(path:&Path,manifest:&Path,out:&Path){
    let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");
    for file in ["listbox_items_ffi.h","listbox_items_callback.inc"] {
        let original=manifest.join("engine").join(file);
        println!("cargo:rerun-if-changed={}",original.display());
        fs::copy(original,out.join(format!("notex_{file}"))).unwrap();
    }
    source.insert_str(0,"#include \"notex_listbox_items_ffi.h\"\n");
    let signature="[[nodiscard]] ListItemData Get(size_t index) const noexcept";
    let start=source.find(signature).unwrap();
    let open=start+source[start..].find('{').unwrap()+1;
    let end=open+source[open..].find("\n\t}").unwrap();
    fs::write(out.join("notex_reference_listbox_get_body.inc"),&source[open..end]).unwrap();
    source.replace_range(open..end,"\n static_assert(sizeof(ListItemData)==sizeof(NotexListItem));\n static_assert(offsetof(ListItemData,pixId)==offsetof(NotexListItem,image));\n NotexListItem result{};notex_listbox_get(reinterpret_cast<const NotexListItem*>(data.data()),data.size(),index,\"\",&result);\n return {result.text,result.image};");
    for (name,signature,call) in [
        ("append","void ListBoxX::AppendListItem(const char *text, const char *numword)","notex_listbox_items(&context,1,0,0,text,numword,callback);"),
        ("list","void ListBoxX::SetList(const char *list, char separator, char typesep)","notex_listbox_items(&context,0,separator,typesep,list,nullptr,callback);"),
        ("clear","void ListBoxX::Clear() noexcept","notex_listbox_items(&context,2,0,0,nullptr,nullptr,callback);"),
        ("select","void ListBoxX::Select(int n)","notex_listbox_items(&context,3,n,0,nullptr,nullptr,callback);"),
        ("options","void ListBoxX::SetOptions(ListOptions options_)","options=options_;frameStyle=notex_listbox_frame_style(static_cast<unsigned int>(options.options));"),
    ]{
        let start=source.find(signature).unwrap();
        let open=start+source[start..].find(" {\n").unwrap()+2;
        let end=open+source[open..].find("\n}\n").unwrap();
        fs::write(out.join(format!("notex_reference_listbox_items_{name}.inc")),&source[start..end+3]).unwrap();
        let body=if name=="options" {format!("\n {call}\n")} else {format!("\n#include \"notex_listbox_items_callback.inc\"\n {call}\n if(context.failure)std::rethrow_exception(context.failure);\n")};
        fs::write(out.join(format!("notex_listbox_items_{name}_body.inc")),&body).unwrap();
        source.replace_range(open..end,&body);
    }
    fs::write(path,source).unwrap();
}

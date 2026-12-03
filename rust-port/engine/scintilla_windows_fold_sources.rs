use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).unwrap();
    replace(&mut source, output);
    fs::write(path, source).unwrap();
}
pub fn replace(source: &mut String, output: &Path) {
    let create = "void CreateFoldMap(int codePage, FoldMap *foldingMap)";
    let first = source.find(create).unwrap();
    let last = first + source[first..].find("\n}\n").unwrap() + 2;
    let mut original = source[first..last].to_owned();
    original.push('\n');
    source.replace_range(first..last, CREATE);
    let class_first = source
        .find("class CaseFolderDBCS : public CaseFolderTable {")
        .unwrap();
    let class_last = class_first + source[class_first..].find("\n};").unwrap() + 3;
    original.push_str(&source[class_first..class_last]);
    original.push('\n');
    let ctor = source
        .find("\texplicit CaseFolderDBCS(UINT cp_) : cp(cp_) {")
        .unwrap();
    let ctor_end = ctor + source[ctor..].find("\n\t}\n").unwrap() + 3;
    source.replace_range(ctor..ctor_end, CONSTRUCTOR);
    let signature = "size_t CaseFolderDBCS::Fold(char *folded, [[maybe_unused]] size_t sizeFolded, const char *mixed, size_t lenMixed)";
    let first = source.find(signature).unwrap();
    let last = first + source[first..].find("\n}\n").unwrap() + 2;
    original.push_str(&source[first..last]);
    original.push('\n');
    source.replace_range(first..last, FOLD);
    let class_first = source
        .find("class CaseFolderDBCS : public CaseFolderTable {")
        .unwrap();
    let fold_end = source.find(FOLD).unwrap() + FOLD.len();
    let ported_class = source[class_first..fold_end].to_owned();
    let signature = "std::unique_ptr<CaseFolder> ScintillaWin::CaseFolderForEncoding()";
    let first = source.find(signature).unwrap();
    let last = first + source[first..].find("\n}\n").unwrap() + 2;
    original.push_str(&source[first..last]);
    original.push('\n');
    source.replace_range(first..last, FACTORY);
    let first = source.find(CREATE).unwrap();
    source.insert_str(first, DECLARATIONS);
    fs::write(output.join("notex_reference_windows_fold.inc"), original).unwrap();
    fs::write(
        output.join("notex_windows_fold_adapter.inc"),
        format!("{DECLARATIONS}\n{CREATE}\n{ported_class}\n{FACTORY}"),
    )
    .unwrap();
}
const DECLARATIONS: &str = r#"
using NotexWindowsFoldCall=bool (*)(void *,int,size_t,size_t,size_t *)noexcept;
extern "C" void notex_windows_fold_control(void *,NotexWindowsFoldCall,int,int)noexcept;
extern "C" size_t notex_windows_dbcs_fold(void *,NotexWindowsFoldCall,int,char *,const char *,size_t)noexcept;
static_assert(safeFoldingSize==20&&highByteFirst==128&&highByteLast==255&&minTrailByte==48&&sizeof(DBCSPair)==2);
"#;
const CREATE: &str = r#"
void CreateFoldMap(int codePage,FoldMap *foldingMap){
 struct Context{int page;FoldMap *map;wchar_t point;const char *folded;std::array<wchar_t,20> wide;std::array<char,20> back;std::exception_ptr failure;};Context context{codePage,foldingMap,0,nullptr,{},{},{}};
 const auto native=+[](void *opaque,int op,size_t a,size_t b,size_t *reply)noexcept{
  auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{switch(op){
   case 0:(*c.map)[a]={static_cast<char>(b),static_cast<char>(b>>8)};break;
   case 1:{const char pair[]={static_cast<char>(a),static_cast<char>(a>>8)};*reply=WideCharLenFromMultiByte(c.page,std::string_view(pair,2));break;}
   case 2:{const char pair[]={static_cast<char>(a),static_cast<char>(a>>8)};c.point=0;WideCharFromMultiByte(c.page,std::string_view(pair,2),&c.point,1);*reply=c.point;break;}
   case 3:c.folded=CaseConvert(c.point,CaseConversion::fold);*reply=c.folded!=nullptr;break;
   case 4:c.wide={};*reply=UTF16FromUTF8(c.folded,c.wide.data(),c.wide.size());break;
   case 5:c.back={};*reply=MultiByteFromWideChar(c.page,std::wstring(c.wide.data(),a),c.back.data(),c.back.size());break;
   case 6:*reply=static_cast<unsigned char>(c.back[0])|(size_t(static_cast<unsigned char>(c.back[1]))<<8);break;
   case 7:(*c.map)[a]={static_cast<char>(b),static_cast<char>(b>>8)};break;
  }return true;}catch(...){c.failure=std::current_exception();return false;}
 };
 notex_windows_fold_control(&context,native,0,codePage);if(context.failure)std::rethrow_exception(context.failure);
}
"#;
const CONSTRUCTOR: &str = r#"
 explicit CaseFolderDBCS(UINT cp_):cp(cp_){
  struct Context{CaseFolderDBCS &d;FoldMap *created;std::exception_ptr failure;};Context context{*this,nullptr,{}};
  const auto native=+[](void *opaque,int op,size_t,size_t,size_t *reply)noexcept{
   auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{switch(op){
    case 0:c.d.foldingMap=DBCSGetFoldMap(c.d.cp);*reply=c.d.foldingMap!=nullptr;break;
    case 1:c.created=DBCSCreateFoldMap(c.d.cp);break;case 2:CreateFoldMap(c.d.cp,c.created);break;case 3:c.d.foldingMap=c.created;break;
   }return true;}catch(...){c.failure=std::current_exception();return false;}
  };
  notex_windows_fold_control(&context,native,1,cp);if(context.failure)std::rethrow_exception(context.failure);
 }
"#;
const FOLD: &str = r#"
size_t CaseFolderDBCS::Fold(char *folded,[[maybe_unused]] size_t sizeFolded,const char *mixed,size_t lenMixed){
 assert(lenMixed<=sizeFolded);
 struct Context{CaseFolderDBCS &d;std::exception_ptr failure;};Context context{*this,{}};
 const auto native=+[](void *opaque,int op,size_t a,size_t,size_t *reply)noexcept{
  auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{switch(op){
   case 0:{const char *pair=c.d.foldingMap->at(a).chars;assert(pair[0]);assert(pair[1]);*reply=static_cast<unsigned char>(pair[0])|(size_t(static_cast<unsigned char>(pair[1]))<<8);break;}
   case 1:*reply=static_cast<unsigned char>(c.d.mapping[a]);break;
  }return true;}catch(...){c.failure=std::current_exception();return false;}
 };
 const size_t result=notex_windows_dbcs_fold(&context,native,cp,folded,mixed,lenMixed);if(context.failure)std::rethrow_exception(context.failure);assert(result==lenMixed);return result;
}
"#;
const FACTORY: &str = r#"
std::unique_ptr<CaseFolder> ScintillaWin::CaseFolderForEncoding(){
 struct Context{ScintillaWin &d;UINT page;std::unique_ptr<CaseFolder> result;std::unique_ptr<CaseFolderTable> table;char input[2];std::array<wchar_t,20> character,lower;std::array<char,20> lowered;const char *folded;std::exception_ptr failure;};Context context{*this,0,{},{},{'A',0},{},{},{},nullptr,{}};
 const auto native=+[](void *opaque,int op,size_t a,size_t b,size_t *reply)noexcept{
  auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;try{switch(op){
   case 0:c.page=c.d.CodePageOfDocument();*reply=c.page;break;case 1:c.result=std::make_unique<CaseFolderUnicode>();break;case 2:*reply=c.d.pdoc->dbcsCodePage;break;
   case 3:c.result=std::make_unique<CaseFolderDBCS>(static_cast<UINT>(a));break;case 4:c.table=std::make_unique<CaseFolderTable>();break;
   case 5:c.input[0]=static_cast<char>(a);*reply=WideCharFromMultiByte(c.page,c.input,c.character.data(),c.character.size());break;
   case 6:c.folded=CaseConvert(c.character[0],CaseConversion::fold);*reply=c.folded!=nullptr;break;
   case 7:*reply=UTF16FromUTF8(std::string_view(c.folded),c.lower.data(),c.lower.size());break;
   case 8:*reply=MultiByteFromWideChar(c.page,std::wstring_view(c.lower.data(),1),c.lowered.data(),c.lowered.size());break;
   case 9:*reply=static_cast<unsigned char>(c.lowered[0]);break;case 10:c.table->SetTranslation(static_cast<char>(a),static_cast<char>(b));break;
   case 11:c.result=std::move(c.table);break;
  }return true;}catch(...){c.failure=std::current_exception();return false;}
 };
 notex_windows_fold_control(&context,native,2,0);if(context.failure)std::rethrow_exception(context.failure);return std::move(context.result);
}
"#;

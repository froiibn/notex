// Shared superset facade: each lexer exercises only its own declarations.

struct IDocument{ptrdiff_t Length()const{Log(10);return documentSize;}};
struct PropSetSimple{PropSetSimple(){Log(11);}~PropSetSimple(){Log(12,{},false);}
 const char*Get(const char*){Log(13);return propertyText;}
};
struct Accessor{
 IDocument*document;PropSetSimple*pprops;PropSetSimple fallback;
 explicit Accessor(IDocument*d,PropSetSimple*p=nullptr):document(d),pprops(p?p:&fallback){Log(14);}
 ~Accessor(){Log(15,{},false);}
 ptrdiff_t Length()const{Log(16);return documentSize;}
 void StartAt(size_t n){Log(17,{static_cast<int64_t>(n)});}void StartSegment(size_t n){Log(18,{static_cast<int64_t>(n)});}void Flush(){Log(19);}
 ptrdiff_t GetLine(size_t n){Log(20,{static_cast<int64_t>(n)});return previousLine;}
 ptrdiff_t LineStart(ptrdiff_t line){Log(21,{line});return linePosition;}
 int GetLineState(ptrdiff_t line){Log(22,{line});return lineState;}
 int GetPropertyInt(const char*key,int value=0){Log(23,{int64_t(Hash(key)),value});return int((Hash(key)^scenario)%7)-3;}
};
using LexAccessor=Accessor;
struct StyleContext{
 StyleContext(size_t start,size_t length,int style,Accessor&){Log(24,{int64_t(start),int64_t(length),style});}
 ~StyleContext(){Log(25,{},false);}void Complete(){Log(26);}
};
struct StubCursor{};
StubCursor Cursor(StyleContext&){Log(27);return{};}StubCursor Snapshot(StyleContext&c){return Cursor(c);}
struct WordList{bool InList(const char*word)const{Log(28,{int64_t(Hash(word))});return scenario&1;}};
struct KeywordCollection:WordList{WordList*data(){return this;}operator WordList*(){return this;}};
struct SubStyles{int Classifier(int style){Log(29,{style});return 713;}};
struct PythonLexCall{template<class...A>PythonLexCall(IDocument*,A&&...){Log(30);}~PythonLexCall(){Log(31,{},false);}};
struct RustFoldOptions{unsigned flags;const char*explicitStart;const char*explicitEnd;};
[[maybe_unused]] static bool ValidRange(size_t start,ptrdiff_t length,size_t size){Log(32,{int64_t(start),length,int64_t(size)});return notex_lexer_adapter_valid_range(start,length,size,true);}
[[maybe_unused]] static bool Valid(size_t start,ptrdiff_t length,Accessor&a){return ValidRange(start,length,a.Length());}
[[maybe_unused]] static bool Valid(size_t start,ptrdiff_t length,IDocument*d){return ValidRange(start,length,d->Length());}
[[maybe_unused]] static bool ValidRange(size_t start,ptrdiff_t length,Accessor&a){return Valid(start,length,a);}
[[maybe_unused]] static bool ValidRange(Accessor&a,size_t start,ptrdiff_t length){return Valid(start,length,a);}
[[maybe_unused]] static bool ValidRustRange(Accessor&a,size_t start,ptrdiff_t length){return Valid(start,length,a);}
[[maybe_unused]] static bool IsValidRange(size_t start,ptrdiff_t length,size_t size){return ValidRange(start,length,size);}
struct Options {
 bool allUppercaseDocKeyword{};
 bool allowMultilineStr{};
 bool backQuotedStrings{};
 bool base2or8Literals{};
 bool compact{};
 int decoratorAttributes{};
 bool fold{};
 bool foldAtElse{};
 bool foldAtModule{};
 bool foldComment{};
 bool foldCommentExplicit{};
 bool foldCommentMultiline{};
 bool foldCommentPOD{};
 bool foldCompact{};
 bool foldExplicitAnywhere{};
 std::string foldExplicitEnd{};
 std::string foldExplicitStart{};
 bool foldOnlyBegin{};
 bool foldPOD{};
 bool foldPackage{};
 bool foldPreprocessor{};
 bool foldPreprocessorElse{};
 bool foldQuotes{};
 bool foldSyntaxBased{};
 int identifierAttributes{};
 bool keywords2NoSubIdentifiers{};
 bool pep701StringsF{};
 bool portStyling{};
 bool sqlAllowDottedWord{};
 bool sqlBackslashEscapes{};
 bool sqlBackticksIdentifier{};
 bool sqlNumbersignComment{};
 bool stringsB{};
 bool stringsF{};
 bool stringsOverNewline{};
 bool stringsT{};
 bool stringsU{};
 bool trackPreprocessor{};
 bool unicodeIdentifiers{};
 bool updatePreprocessor{};
 bool verbatimStrings{};
 int whingeLevel{};
};
[[maybe_unused]] static Options options;
[[maybe_unused]] static KeywordCollection directiveKeywords,docKeywords,keywords,keywords1,keywords2,keywords2NoSubIdentifiers,keywords3,keywords4,keywords5,keywordsPrimary,keywordsSecondary,keywordsTertiary,keywordsTypes,kw_pldoc,kw_sqlplus,kw_user1,kw_user2,kw_user3,kw_user4,majorKeywords,minorKeywords,ppDefinitions;
[[maybe_unused]] static KeywordCollection words;[[maybe_unused]] static SubStyles subStyles;[[maybe_unused]] static void*state=nullptr;[[maybe_unused]] static void*rustState=nullptr;[[maybe_unused]] static bool script=false,Tacl=false,fold=false;
using PoCursor=StubCursor;
using PovCursor=StubCursor;
using RegistryCursor=StubCursor;
using SorcusCursor=StubCursor;
using SpecmanCursor=StubCursor;
using SpiceCursor=StubCursor;
using TomlCursor=StubCursor;

template<class T>int64_t Encode(const T&value){
 if constexpr(std::is_integral_v<T>||std::is_enum_v<T>)return static_cast<int64_t>(value);
 else if constexpr(std::is_pointer_v<T>){
  if constexpr(std::is_same_v<std::remove_cv_t<std::remove_pointer_t<T>>,RustFoldOptions>){Log(34,{value->flags,value->explicitStart?1:0,int64_t(Hash(value->explicitStart)),value->explicitEnd?1:0,int64_t(Hash(value->explicitEnd))});}
  return value?1:0;
 }else return 1;
}
template<class...A>void NativeCall(uint64_t name,A&&...a){std::vector<int64_t>values{int64_t(name),Encode(a)...};Log(33,std::move(values));}
template<class...A>void notex_caml_lex(A&&...a){NativeCall(Hash("notex_caml_lex"),std::forward<A>(a)...);}
template<class...A>void notex_nim_fold(A&&...a){NativeCall(Hash("notex_nim_fold"),std::forward<A>(a)...);}
template<class...A>void notex_nix_lex(A&&...a){NativeCall(Hash("notex_nix_lex"),std::forward<A>(a)...);}
template<class...A>void notex_opal_lex(A&&...a){NativeCall(Hash("notex_opal_lex"),std::forward<A>(a)...);}
template<class...A>void notex_pascal_fold(A&&...a){NativeCall(Hash("notex_pascal_fold"),std::forward<A>(a)...);}
template<class...A>void notex_perl_fold(A&&...a){NativeCall(Hash("notex_perl_fold"),std::forward<A>(a)...);}
template<class...A>void notex_plm_fold(A&&...a){NativeCall(Hash("notex_plm_fold"),std::forward<A>(a)...);}
template<class...A>void notex_plm_lex(A&&...a){NativeCall(Hash("notex_plm_lex"),std::forward<A>(a)...);}
template<class...A>void notex_po_fold(A&&...a){NativeCall(Hash("notex_po_fold"),std::forward<A>(a)...);}
template<class...A>void notex_po_lex(A&&...a){NativeCall(Hash("notex_po_lex"),std::forward<A>(a)...);}
template<class...A>void notex_pov_fold(A&&...a){NativeCall(Hash("notex_pov_fold"),std::forward<A>(a)...);}
template<class...A>void notex_pov_lex(A&&...a){NativeCall(Hash("notex_pov_lex"),std::forward<A>(a)...);}
template<class...A>void notex_powershell_fold(A&&...a){NativeCall(Hash("notex_powershell_fold"),std::forward<A>(a)...);}
template<class...A>void notex_progress_fold(A&&...a){NativeCall(Hash("notex_progress_fold"),std::forward<A>(a)...);}
template<class...A>void notex_progress_lex(A&&...a){NativeCall(Hash("notex_progress_lex"),std::forward<A>(a)...);}
template<class...A>void notex_props_fold(A&&...a){NativeCall(Hash("notex_props_fold"),std::forward<A>(a)...);}
template<class...A>void notex_props_lex(A&&...a){NativeCall(Hash("notex_props_lex"),std::forward<A>(a)...);}
template<class...A>void notex_ps_fold(A&&...a){NativeCall(Hash("notex_ps_fold"),std::forward<A>(a)...);}
template<class...A>void notex_python_fold(A&&...a){NativeCall(Hash("notex_python_fold"),std::forward<A>(a)...);}
template<class...A>void notex_python_lex(A&&...a){NativeCall(Hash("notex_python_lex"),std::forward<A>(a)...);}
template<class...A>void notex_r_fold(A&&...a){NativeCall(Hash("notex_r_fold"),std::forward<A>(a)...);}
template<class...A>void notex_raku_fold(A&&...a){NativeCall(Hash("notex_raku_fold"),std::forward<A>(a)...);}
template<class...A>void notex_rebol_fold(A&&...a){NativeCall(Hash("notex_rebol_fold"),std::forward<A>(a)...);}
template<class...A>void notex_rebol_lex(A&&...a){NativeCall(Hash("notex_rebol_lex"),std::forward<A>(a)...);}
template<class...A>void notex_registry_fold(A&&...a){NativeCall(Hash("notex_registry_fold"),std::forward<A>(a)...);}
template<class...A>void notex_registry_lex(A&&...a){NativeCall(Hash("notex_registry_lex"),std::forward<A>(a)...);}
template<class...A>void notex_ruby_fold(A&&...a){NativeCall(Hash("notex_ruby_fold"),std::forward<A>(a)...);}
template<class...A>void notex_rust_fold(A&&...a){NativeCall(Hash("notex_rust_fold"),std::forward<A>(a)...);}
template<class...A>void notex_rust_lex(A&&...a){NativeCall(Hash("notex_rust_lex"),std::forward<A>(a)...);}
template<class...A>void notex_sas_fold(A&&...a){NativeCall(Hash("notex_sas_fold"),std::forward<A>(a)...);}
template<class...A>void notex_scriptol_fold(A&&...a){NativeCall(Hash("notex_scriptol_fold"),std::forward<A>(a)...);}
template<class...A>void notex_scriptol_lex(A&&...a){NativeCall(Hash("notex_scriptol_lex"),std::forward<A>(a)...);}
template<class...A>void notex_search_result_fold(A&&...a){NativeCall(Hash("notex_search_result_fold"),std::forward<A>(a)...);}
template<class...A>void notex_search_result_lex(A&&...a){NativeCall(Hash("notex_search_result_lex"),std::forward<A>(a)...);}
template<class...A>void notex_sinex_fold(A&&...a){NativeCall(Hash("notex_sinex_fold"),std::forward<A>(a)...);}
template<class...A>void notex_sinex_lex(A&&...a){NativeCall(Hash("notex_sinex_lex"),std::forward<A>(a)...);}
template<class...A>void notex_sml_lex(A&&...a){NativeCall(Hash("notex_sml_lex"),std::forward<A>(a)...);}
template<class...A>void notex_sorcus_lex(A&&...a){NativeCall(Hash("notex_sorcus_lex"),std::forward<A>(a)...);}
template<class...A>void notex_specman_fold(A&&...a){NativeCall(Hash("notex_specman_fold"),std::forward<A>(a)...);}
template<class...A>void notex_specman_lex(A&&...a){NativeCall(Hash("notex_specman_lex"),std::forward<A>(a)...);}
template<class...A>void notex_spice_lex(A&&...a){NativeCall(Hash("notex_spice_lex"),std::forward<A>(a)...);}
template<class...A>void notex_sql_fold(A&&...a){NativeCall(Hash("notex_sql_fold"),std::forward<A>(a)...);}
template<class...A>void notex_sql_lex(A&&...a){NativeCall(Hash("notex_sql_lex"),std::forward<A>(a)...);}
template<class...A>void notex_stata_fold(A&&...a){NativeCall(Hash("notex_stata_fold"),std::forward<A>(a)...);}
template<class...A>void notex_sttxt_fold(A&&...a){NativeCall(Hash("notex_sttxt_fold"),std::forward<A>(a)...);}
template<class...A>void notex_tal_fold(A&&...a){NativeCall(Hash("notex_tal_fold"),std::forward<A>(a)...);}
template<class...A>void notex_tal_lex(A&&...a){NativeCall(Hash("notex_tal_lex"),std::forward<A>(a)...);}
template<class...A>void notex_tcl_lex(A&&...a){NativeCall(Hash("notex_tcl_lex"),std::forward<A>(a)...);}
template<class...A>void notex_toml_fold(A&&...a){NativeCall(Hash("notex_toml_fold"),std::forward<A>(a)...);}
template<class...A>void notex_toml_lex(A&&...a){NativeCall(Hash("notex_toml_lex"),std::forward<A>(a)...);}
template<class...A>void notex_vb_fold(A&&...a){NativeCall(Hash("notex_vb_fold"),std::forward<A>(a)...);}
template<class...A>void notex_vb_lex(A&&...a){NativeCall(Hash("notex_vb_lex"),std::forward<A>(a)...);}
template<class...A>void notex_verilog_fold(A&&...a){NativeCall(Hash("notex_verilog_fold"),std::forward<A>(a)...);}
template<class...A>void notex_verilog_lex(A&&...a){NativeCall(Hash("notex_verilog_lex"),std::forward<A>(a)...);}
template<class...A>void notex_visualprolog_lex(A&&...a){NativeCall(Hash("notex_visualprolog_lex"),std::forward<A>(a)...);}
template<class...A>void notex_x12_fold(A&&...a){NativeCall(Hash("notex_x12_fold"),std::forward<A>(a)...);}
template<class...A>void notex_x12_lex(A&&...a){NativeCall(Hash("notex_x12_lex"),std::forward<A>(a)...);}
template<class...A>void notex_yaml_fold(A&&...a){NativeCall(Hash("notex_yaml_fold"),std::forward<A>(a)...);}
template<class...A>void notex_yaml_lex(A&&...a){NativeCall(Hash("notex_yaml_lex"),std::forward<A>(a)...);}
template<class...A>void notex_zig_lex(A&&...a){NativeCall(Hash("notex_zig_lex"),std::forward<A>(a)...);}
[[maybe_unused]] static void Setup(){
 options.allUppercaseDocKeyword=((scenario*0x9e3779b9U)>>( 0 ))&1;
 options.allowMultilineStr=((scenario*0x9e3779b9U)>>( 1 ))&1;
 options.backQuotedStrings=((scenario*0x9e3779b9U)>>( 2 ))&1;
 options.base2or8Literals=((scenario*0x9e3779b9U)>>( 3 ))&1;
 options.compact=((scenario*0x9e3779b9U)>>( 4 ))&1;
 options.decoratorAttributes=int(scenario%19)-7;
 options.fold=((scenario*0x9e3779b9U)>>( 6 ))&1;
 options.foldAtElse=((scenario*0x9e3779b9U)>>( 7 ))&1;
 options.foldAtModule=((scenario*0x9e3779b9U)>>( 8 ))&1;
 options.foldComment=((scenario*0x9e3779b9U)>>( 9 ))&1;
 options.foldCommentExplicit=((scenario*0x9e3779b9U)>>( 10 ))&1;
 options.foldCommentMultiline=((scenario*0x9e3779b9U)>>( 11 ))&1;
 options.foldCommentPOD=((scenario*0x9e3779b9U)>>( 12 ))&1;
 options.foldCompact=((scenario*0x9e3779b9U)>>( 13 ))&1;
 options.foldExplicitAnywhere=((scenario*0x9e3779b9U)>>( 14 ))&1;
 options.foldExplicitEnd=(scenario & 8)?"/*end*/":"";
 options.foldExplicitStart=(scenario & 16)?"/*start*/":"";
 options.foldOnlyBegin=((scenario*0x9e3779b9U)>>( 17 ))&1;
 options.foldPOD=((scenario*0x9e3779b9U)>>( 18 ))&1;
 options.foldPackage=((scenario*0x9e3779b9U)>>( 19 ))&1;
 options.foldPreprocessor=((scenario*0x9e3779b9U)>>( 20 ))&1;
 options.foldPreprocessorElse=((scenario*0x9e3779b9U)>>( 21 ))&1;
 options.foldQuotes=((scenario*0x9e3779b9U)>>( 22 ))&1;
 options.foldSyntaxBased=((scenario*0x9e3779b9U)>>( 23 ))&1;
 options.identifierAttributes=int(scenario%19)-7;
 options.keywords2NoSubIdentifiers=((scenario*0x9e3779b9U)>>( 1 ))&1;
 options.pep701StringsF=((scenario*0x9e3779b9U)>>( 2 ))&1;
 options.portStyling=((scenario*0x9e3779b9U)>>( 3 ))&1;
 options.sqlAllowDottedWord=((scenario*0x9e3779b9U)>>( 4 ))&1;
 options.sqlBackslashEscapes=((scenario*0x9e3779b9U)>>( 5 ))&1;
 options.sqlBackticksIdentifier=((scenario*0x9e3779b9U)>>( 6 ))&1;
 options.sqlNumbersignComment=((scenario*0x9e3779b9U)>>( 7 ))&1;
 options.stringsB=((scenario*0x9e3779b9U)>>( 8 ))&1;
 options.stringsF=((scenario*0x9e3779b9U)>>( 9 ))&1;
 options.stringsOverNewline=((scenario*0x9e3779b9U)>>( 10 ))&1;
 options.stringsT=((scenario*0x9e3779b9U)>>( 11 ))&1;
 options.stringsU=((scenario*0x9e3779b9U)>>( 12 ))&1;
 options.trackPreprocessor=((scenario*0x9e3779b9U)>>( 13 ))&1;
 options.unicodeIdentifiers=((scenario*0x9e3779b9U)>>( 14 ))&1;
 options.updatePreprocessor=((scenario*0x9e3779b9U)>>( 15 ))&1;
 options.verbatimStrings=((scenario*0x9e3779b9U)>>( 16 ))&1;
 options.whingeLevel=int(scenario%19)-7;
 script=scenario&1;Tacl=scenario&2;fold=scenario&4;
}

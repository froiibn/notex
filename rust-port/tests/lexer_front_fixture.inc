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
 void ChangeLexerState(size_t a,size_t b){Log(36,{int64_t(a),int64_t(b)});}
 void StartAt(size_t n){Log(17,{static_cast<int64_t>(n)});}void StartSegment(size_t n){Log(18,{static_cast<int64_t>(n)});}void Flush(){Log(19);}
 ptrdiff_t GetLine(size_t n){Log(20,{static_cast<int64_t>(n)});return previousLine;}
 ptrdiff_t LineStart(ptrdiff_t line){Log(21,{line});return linePosition;}
 int LevelAt(ptrdiff_t line){Log(38,{line});return lineState;}int StyleAt(ptrdiff_t p){Log(39,{p});return lineState;}
 int GetLineState(ptrdiff_t line){Log(22,{line});return lineState;}
 int GetPropertyInt(const char*key,int value=0){Log(23,{int64_t(Hash(key)),value});return int((Hash(key)^scenario)%7)-3;}
};
using LexAccessor=Accessor;
struct StyleContext{
 StyleContext(size_t start,size_t length,int style,Accessor&){Log(24,{int64_t(start),int64_t(length),style});}
 ~StyleContext(){Log(25,{},false);}void Complete(){Log(26);}
};
struct StubCursor{size_t position=0;int state=0;};using CppCursor=StubCursor;
StubCursor SnapshotCpp(StyleContext&c);
StubCursor Cursor(StyleContext&){Log(27);return{};}StubCursor Snapshot(StyleContext&c){return Cursor(c);}StubCursor SnapshotCpp(StyleContext&c){return Cursor(c);}
struct WordList{ptrdiff_t Length()const{Log(35);return scenario%7;}bool InList(std::string_view value)const{Log(28,{int64_t(Hash(std::string(value).c_str()))});return scenario&1;}bool InList(const char*word)const{Log(28,{int64_t(Hash(word))});return scenario&1;}};
struct WordListAbridged:WordList{bool kwAbridged=false,kwHasSection=false;};
struct KeywordCollection:WordListAbridged{WordList*data(){return this;}operator WordList*(){return this;}};
struct ClassifierResult{int ValueFor(std::string_view word)const{return int(word.size());}};struct SubStyles{const ClassifierResult& Classifier(int style)const{[[maybe_unused]] static const ClassifierResult result{};Log(29,{style});return result;}};
struct PythonLexCall{template<class...A>PythonLexCall(IDocument*,A&&...){Log(30);}~PythonLexCall(){Log(31,{},false);}};
struct CppFoldOptions{unsigned flags;const char*explicitStart;const char*explicitEnd;};struct NotexDFoldOptions{unsigned flags;const char*explicitStart;const char*explicitEnd;};
struct HtmlLexConfig{unsigned flags;int asp;int php;WordList*words[6];const ClassifierResult*classes[7];};
struct RustFoldOptions{unsigned flags;const char*explicitStart;const char*explicitEnd;};
[[maybe_unused]] static bool ValidRange(size_t start,ptrdiff_t length,size_t size){Log(32,{int64_t(start),length,int64_t(size)});return notex_lexer_adapter_valid_range(start,length,size,true);}
[[maybe_unused]] static bool Valid(size_t start,ptrdiff_t length,Accessor&a){return ValidRange(start,length,a.Length());}
[[maybe_unused]] static bool Valid(size_t start,ptrdiff_t length,IDocument*d){return ValidRange(start,length,d->Length());}
[[maybe_unused]] static bool ValidRange(size_t start,ptrdiff_t length,Accessor&a){return Valid(start,length,a);}
[[maybe_unused]] static bool ValidRange(Accessor&a,size_t start,ptrdiff_t length){return Valid(start,length,a);}
[[maybe_unused]] static bool ValidRustRange(Accessor&a,size_t start,ptrdiff_t length){return Valid(start,length,a);}
[[maybe_unused]] static bool IsValidRange(size_t start,ptrdiff_t length,size_t size){return ValidRange(start,length,size);}
struct Options {
 bool magicHash{},allowQuotes{},implicitParams{},highlightSafe{},cpp{};
 bool allowASPinHTML{};
 bool allowASPinXML{};
 bool allowComments{};
 int allowPHPinHTML{};
 int allowPHPinXML{};
 bool allowScripts{};
 int aspDefaultLanguage{};
 bool baanFoldInnerLevel{};
 bool baanFoldKeywordsBased{};
 bool baanFoldSections{};
 bool baanFoldSyntaxBased{};
 bool baanStylingWithinPreprocessor{};
 int backQuotedStrings{};
 bool base2or8Literals{};
 bool caseSensitive{};
 int commandSubstitution{};
 std::string commentChar{};
 bool compact{};
 bool continuationOnlyStrings{};
 bool enablePreprocessor{};
 bool escapeSequence{};
 bool fold{};
 bool foldAtElse{};
 int foldAtElseInt{};
 bool foldComment{};
 bool foldCommentExplicit{};
 bool foldCommentMultiLine{};
 bool foldCommentMultiline{};
 bool foldCommentStream{};
 bool foldCompact{};
 bool foldDocstring{};
 bool foldExplicitAnywhere{};
 std::string foldExplicitEnd{};
 std::string foldExplicitStart{};
 bool foldHTML{};
 bool foldHTMLPreprocessor{};
 bool foldHeredoc{};
 bool foldImports{};
 bool foldPreprocessor{};
 bool foldPreprocessorAtElse{};
 bool foldQuotes{};
 bool foldSyntaxBased{};
 bool foldXmlAtTagOpen{};
 bool hashquotedStrings{};
 bool highlightLexerror{};
 bool highlightTypeannotation{};
 bool identifiersAllowDollars{};
 bool identifiersAllowHashes{};
 bool isDjango{};
 bool isMako{};
 bool keywords2NoSubIdentifiers{};
 bool nestedBackticks{};
 std::string specialParameter{};
 bool stringsOverNewline{};
 bool stylingInsideBackticks{};
 bool stylingInsideHeredoc{};
 bool stylingInsideParameter{};
 bool stylingInsideString{};
 bool stylingWithinPreprocessor{};
 bool trackPreprocessor{};
 bool triplequotedStrings{};
 bool unicodeIdentifiers{};
 bool updatePreprocessor{};
 bool verbatimStringsAllowEscapes{};
 int whingeLevel{};
 char Delimiter()const{return '~';}
};
[[maybe_unused]] static Options options;
[[maybe_unused]] static KeywordCollection keywords,keywords2,keywords2NoSubIdentifiers,keywords3,keywords4,keywords5,keywords6,keywords7,keywords8,keywords9,keywordsHTML,keywordsJS,keywordsPHP,keywordsPy,keywordsSGML,keywordsVB;
[[maybe_unused]] static KeywordCollection identifiers2,identifiers3,identifiers4;[[maybe_unused]] static KeywordCollection words;[[maybe_unused]] static KeywordCollection wordLists[16];[[maybe_unused]] static KeywordCollection keywordlists[16];[[maybe_unused]] static KeywordCollection directives,cpuInstruction,mathInstruction,registers,directive,directiveOperand,extInstruction,directives4foldstart,directives4foldend,ffi,reserved_operators;[[maybe_unused]] static SubStyles subStyles;[[maybe_unused]] static void*state=nullptr;[[maybe_unused]] static void*rustState=nullptr;[[maybe_unused]] static bool script=false,Tacl=false,fold=false,caseSensitive=false,hasIdentifierOptions=false,isXml=false,isPHPScript=false,literate=false;[[maybe_unused]] static char comment_char='!',commentChar='!';[[maybe_unused]] static int foldFamily=0;[[maybe_unused]] static ptrdiff_t firstImportLine=0;[[maybe_unused]] static int firstImportIndent=0;[[maybe_unused]] static int separators=0;[[maybe_unused]] static bool highlightAllUN=false;[[maybe_unused]] static void*lexer=nullptr;[[maybe_unused]] static PropSetSimple props;[[maybe_unused]] static constexpr const char*BASH_SPECIAL_PARAMETER="#@?*$-!";
using AvsCursor=StubCursor;
using BibtexCursor=StubCursor;
using CppCursor=StubCursor;
using DmapCursor=StubCursor;
using EScriptCursor=StubCursor;
using JsonCursor=StubCursor;

template<class T>int64_t Encode(const T&value){
 if constexpr(std::is_integral_v<T>||std::is_enum_v<T>)return static_cast<int64_t>(value);
 else if constexpr(std::is_pointer_v<T>){
  if constexpr(std::is_same_v<std::remove_cv_t<std::remove_pointer_t<T>>,HtmlLexConfig>){Log(37,{value->flags,value->asp,value->php});}
  else if constexpr(std::is_same_v<std::remove_cv_t<std::remove_pointer_t<T>>,char>){return int64_t(Hash(value));}
  else if constexpr(std::is_same_v<std::remove_cv_t<std::remove_pointer_t<T>>,RustFoldOptions>||std::is_same_v<std::remove_cv_t<std::remove_pointer_t<T>>,CppFoldOptions>||std::is_same_v<std::remove_cv_t<std::remove_pointer_t<T>>,NotexDFoldOptions>){Log(34,{value->flags,int64_t(Hash(value->explicitStart)),int64_t(Hash(value->explicitEnd))});}
  return value?1:0;
 }else return 1;
}
template<class...A>void NativeCall(uint64_t name,A&&...a){std::vector<int64_t>values{int64_t(name),Encode(a)...};Log(33,std::move(values));}
template<class...A>void notex_apdl_fold(A&&...a){NativeCall(Hash("notex_apdl_fold"),std::forward<A>(a)...);}
template<class...A>void notex_asm_fold(A&&...a){NativeCall(Hash("notex_asm_fold"),std::forward<A>(a)...);}
template<class...A>void notex_asm_lex(A&&...a){NativeCall(Hash("notex_asm_lex"),std::forward<A>(a)...);}
template<class...A>void notex_asy_fold(A&&...a){NativeCall(Hash("notex_asy_fold"),std::forward<A>(a)...);}
template<class...A>void notex_ave_fold(A&&...a){NativeCall(Hash("notex_ave_fold"),std::forward<A>(a)...);}
template<class...A>void notex_avs_fold(A&&...a){NativeCall(Hash("notex_avs_fold"),std::forward<A>(a)...);}
template<class...A>void notex_avs_lex(A&&...a){NativeCall(Hash("notex_avs_lex"),std::forward<A>(a)...);}
template<class...A>void notex_baan_fold(A&&...a){NativeCall(Hash("notex_baan_fold"),std::forward<A>(a)...);}
template<class...A>void notex_baan_lex(A&&...a){NativeCall(Hash("notex_baan_lex"),std::forward<A>(a)...);}
template<class...A>void notex_bash_fold(A&&...a){NativeCall(Hash("notex_bash_fold"),std::forward<A>(a)...);}
template<class...A>void notex_bash_lex(A&&...a){NativeCall(Hash("notex_bash_lex"),std::forward<A>(a)...);}
template<class...A>void notex_basic_fold(A&&...a){NativeCall(Hash("notex_basic_fold"),std::forward<A>(a)...);}
template<class...A>void notex_batch_lex(A&&...a){NativeCall(Hash("notex_batch_lex"),std::forward<A>(a)...);}
template<class...A>void notex_bibtex_lex(A&&...a){NativeCall(Hash("notex_bibtex_lex"),std::forward<A>(a)...);}
template<class...A>void notex_bullant_lex(A&&...a){NativeCall(Hash("notex_bullant_lex"),std::forward<A>(a)...);}
template<class...A>void notex_cil_fold(A&&...a){NativeCall(Hash("notex_cil_fold"),std::forward<A>(a)...);}
template<class...A>void notex_cil_lex(A&&...a){NativeCall(Hash("notex_cil_lex"),std::forward<A>(a)...);}
template<class...A>void notex_cmake_fold(A&&...a){NativeCall(Hash("notex_cmake_fold"),std::forward<A>(a)...);}
template<class...A>void notex_cmake_lex(A&&...a){NativeCall(Hash("notex_cmake_lex"),std::forward<A>(a)...);}
template<class...A>void notex_conf_lex(A&&...a){NativeCall(Hash("notex_conf_lex"),std::forward<A>(a)...);}
template<class...A>void notex_cpp_fold(A&&...a){NativeCall(Hash("notex_cpp_fold"),std::forward<A>(a)...);}
template<class...A>bool notex_cpp_lex(A&&...a){NativeCall(Hash("notex_cpp_lex"),std::forward<A>(a)...);return scenario&1;}
template<class...A>void notex_crontab_lex(A&&...a){NativeCall(Hash("notex_crontab_lex"),std::forward<A>(a)...);}
template<class...A>void notex_csound_fold(A&&...a){NativeCall(Hash("notex_csound_fold"),std::forward<A>(a)...);}
template<class...A>void notex_d_fold(A&&...a){NativeCall(Hash("notex_d_fold"),std::forward<A>(a)...);}
template<class...A>void notex_dart_fold(A&&...a){NativeCall(Hash("notex_dart_fold"),std::forward<A>(a)...);}
template<class...A>void notex_diff_fold(A&&...a){NativeCall(Hash("notex_diff_fold"),std::forward<A>(a)...);}
template<class...A>void notex_diff_lex(A&&...a){NativeCall(Hash("notex_diff_lex"),std::forward<A>(a)...);}
template<class...A>void notex_dmap_fold(A&&...a){NativeCall(Hash("notex_dmap_fold"),std::forward<A>(a)...);}
template<class...A>void notex_dmap_lex(A&&...a){NativeCall(Hash("notex_dmap_lex"),std::forward<A>(a)...);}
template<class...A>void notex_dmis_fold(A&&...a){NativeCall(Hash("notex_dmis_fold"),std::forward<A>(a)...);}
template<class...A>void notex_edifact_fold(A&&...a){NativeCall(Hash("notex_edifact_fold"),std::forward<A>(a)...);}
template<class...A>void notex_edifact_lex(A&&...a){NativeCall(Hash("notex_edifact_lex"),std::forward<A>(a)...);}
template<class...A>void notex_escript_fold(A&&...a){NativeCall(Hash("notex_escript_fold"),std::forward<A>(a)...);}
template<class...A>void notex_escript_lex(A&&...a){NativeCall(Hash("notex_escript_lex"),std::forward<A>(a)...);}
template<class...A>void notex_flagship_fold(A&&...a){NativeCall(Hash("notex_flagship_fold"),std::forward<A>(a)...);}
template<class...A>void notex_flagship_lex(A&&...a){NativeCall(Hash("notex_flagship_lex"),std::forward<A>(a)...);}
template<class...A>void notex_fsharp_fold(A&&...a){NativeCall(Hash("notex_fsharp_fold"),std::forward<A>(a)...);}
template<class...A>void notex_gap_fold(A&&...a){NativeCall(Hash("notex_gap_fold"),std::forward<A>(a)...);}
template<class...A>void notex_gdscript_fold(A&&...a){NativeCall(Hash("notex_gdscript_fold"),std::forward<A>(a)...);}
template<class...A>void notex_gdscript_lex(A&&...a){NativeCall(Hash("notex_gdscript_lex"),std::forward<A>(a)...);}
template<class...A>void notex_gui4cli_fold(A&&...a){NativeCall(Hash("notex_gui4cli_fold"),std::forward<A>(a)...);}
template<class...A>void notex_haskell_fold(A&&...a){NativeCall(Hash("notex_haskell_fold"),std::forward<A>(a)...);}
template<class...A>void notex_haskell_lex(A&&...a){NativeCall(Hash("notex_haskell_lex"),std::forward<A>(a)...);}
template<class...A>void notex_hollywood_lex(A&&...a){NativeCall(Hash("notex_hollywood_lex"),std::forward<A>(a)...);}
template<class...A>void notex_html_lex(A&&...a){NativeCall(Hash("notex_html_lex"),std::forward<A>(a)...);}
template<class...A>void notex_inno_fold(A&&...a){NativeCall(Hash("notex_inno_fold"),std::forward<A>(a)...);}
template<class...A>void notex_inno_lex(A&&...a){NativeCall(Hash("notex_inno_lex"),std::forward<A>(a)...);}
template<class...A>void notex_json_fold(A&&...a){NativeCall(Hash("notex_json_fold"),std::forward<A>(a)...);}
template<class...A>void notex_json_lex(A&&...a){NativeCall(Hash("notex_json_lex"),std::forward<A>(a)...);}
template<class...A>void notex_julia_fold(A&&...a){NativeCall(Hash("notex_julia_fold"),std::forward<A>(a)...);}
template<class...A>void notex_julia_lex(A&&...a){NativeCall(Hash("notex_julia_lex"),std::forward<A>(a)...);}
template<class...A>void notex_lisp_fold(A&&...a){NativeCall(Hash("notex_lisp_fold"),std::forward<A>(a)...);}
template<class...A>void notex_lisp_lex(A&&...a){NativeCall(Hash("notex_lisp_lex"),std::forward<A>(a)...);}
template<class...A>void notex_lot_fold(A&&...a){NativeCall(Hash("notex_lot_fold"),std::forward<A>(a)...);}
template<class...A>void notex_lot_lex(A&&...a){NativeCall(Hash("notex_lot_lex"),std::forward<A>(a)...);}
template<class...A>void notex_lout_fold(A&&...a){NativeCall(Hash("notex_lout_fold"),std::forward<A>(a)...);}
template<class...A>void notex_make_lex(A&&...a){NativeCall(Hash("notex_make_lex"),std::forward<A>(a)...);}
template<class...A>void notex_maxima_lex(A&&...a){NativeCall(Hash("notex_maxima_lex"),std::forward<A>(a)...);}
template<class...A>void notex_metapost_fold(A&&...a){NativeCall(Hash("notex_metapost_fold"),std::forward<A>(a)...);}
template<class...A>void notex_metapost_lex(A&&...a){NativeCall(Hash("notex_metapost_lex"),std::forward<A>(a)...);}
template<class...A>void notex_mssql_fold(A&&...a){NativeCall(Hash("notex_mssql_fold"),std::forward<A>(a)...);}
template<class...A>void notex_mssql_lex(A&&...a){NativeCall(Hash("notex_mssql_lex"),std::forward<A>(a)...);}
using OptionsHaskell=Options;
#include "notex_reference_lexer_front_haskell_flags.inc"
struct LexerCPP{SubStyles subStyles;WordList wordLists[16];};
template<class...A>void notex_cpp_colour_to(A&&...a){NativeCall(Hash("notex_cpp_colour_to"),std::forward<A>(a)...);}
template<class...A>ptrdiff_t notex_bibtex_start(A&&...a){NativeCall(Hash("notex_bibtex_start"),std::forward<A>(a)...);return linePosition;}
template<class...A>ptrdiff_t notex_dmap_lex_start(A&&...a){NativeCall(Hash("notex_dmap_lex_start"),std::forward<A>(a)...);return linePosition;}
template<class...A>void notex_eiffel_fold_indent(A&&...a){NativeCall(Hash("notex_eiffel_fold_indent"),std::forward<A>(a)...);}
template<class...A>void notex_eiffel_fold_keywords(A&&...a){NativeCall(Hash("notex_eiffel_fold_keywords"),std::forward<A>(a)...);}
[[maybe_unused]] static void Setup(){
options.magicHash=scenario&1;options.allowQuotes=scenario&2;options.implicitParams=scenario&4;options.highlightSafe=scenario&8;options.cpp=scenario&16;keywords.kwAbridged=(scenario*0x9e3779b9U)&1;keywords.kwHasSection=(scenario*0x9e3779b9U)&2;keywords2.kwAbridged=((scenario*0x9e3779b9U)>>1)&1;keywords2.kwHasSection=((scenario*0x9e3779b9U)>>10)&1;keywords3.kwAbridged=((scenario*0x9e3779b9U)>>2)&1;keywords3.kwHasSection=((scenario*0x9e3779b9U)>>11)&1;keywords4.kwAbridged=((scenario*0x9e3779b9U)>>3)&1;keywords4.kwHasSection=((scenario*0x9e3779b9U)>>12)&1;keywords5.kwAbridged=((scenario*0x9e3779b9U)>>4)&1;keywords5.kwHasSection=((scenario*0x9e3779b9U)>>13)&1;keywords6.kwAbridged=((scenario*0x9e3779b9U)>>5)&1;keywords6.kwHasSection=((scenario*0x9e3779b9U)>>14)&1;keywords7.kwAbridged=((scenario*0x9e3779b9U)>>6)&1;keywords7.kwHasSection=((scenario*0x9e3779b9U)>>15)&1;keywords8.kwAbridged=((scenario*0x9e3779b9U)>>7)&1;keywords8.kwHasSection=((scenario*0x9e3779b9U)>>16)&1;keywords9.kwAbridged=((scenario*0x9e3779b9U)>>8)&1;keywords9.kwHasSection=((scenario*0x9e3779b9U)>>17)&1;caseSensitive=scenario&1;hasIdentifierOptions=scenario&2;isXml=scenario&4;isPHPScript=scenario&8;for(unsigned i=0;i<16;i++){wordLists[i].kwAbridged=(scenario>>(i%10))&1;wordLists[i].kwHasSection=(scenario>>((i+4)%10))&1;}
 options.allowASPinHTML=((scenario*0x9e3779b9U)>>( 1 ))&1;
 options.allowASPinXML=((scenario*0x9e3779b9U)>>( 2 ))&1;
 options.allowComments=((scenario*0x9e3779b9U)>>( 3 ))&1;
 options.allowPHPinHTML=int(scenario%19)-7;
 options.allowPHPinXML=int(scenario%19)-7;
 options.allowScripts=((scenario*0x9e3779b9U)>>( 6 ))&1;
 options.aspDefaultLanguage=int(scenario%19)-7;
 options.baanFoldInnerLevel=((scenario*0x9e3779b9U)>>( 8 ))&1;
 options.baanFoldKeywordsBased=((scenario*0x9e3779b9U)>>( 9 ))&1;
 options.baanFoldSections=((scenario*0x9e3779b9U)>>( 10 ))&1;
 options.baanFoldSyntaxBased=((scenario*0x9e3779b9U)>>( 11 ))&1;
 options.baanStylingWithinPreprocessor=((scenario*0x9e3779b9U)>>( 12 ))&1;
 options.backQuotedStrings=int(scenario%19)-7;
 options.base2or8Literals=((scenario*0x9e3779b9U)>>( 14 ))&1;
 options.caseSensitive=((scenario*0x9e3779b9U)>>( 15 ))&1;
 options.commandSubstitution=int(scenario%19)-7;
 options.commentChar=(scenario & 32)?"/*end*/":"";
 options.compact=((scenario*0x9e3779b9U)>>( 18 ))&1;
 options.continuationOnlyStrings=((scenario*0x9e3779b9U)>>( 19 ))&1;
 options.enablePreprocessor=((scenario*0x9e3779b9U)>>( 20 ))&1;
 options.escapeSequence=((scenario*0x9e3779b9U)>>( 21 ))&1;
 options.fold=((scenario*0x9e3779b9U)>>( 22 ))&1;
 options.foldAtElse=((scenario*0x9e3779b9U)>>( 23 ))&1;
 options.foldAtElseInt=int(scenario%19)-7;
 options.foldComment=((scenario*0x9e3779b9U)>>( 1 ))&1;
 options.foldCommentExplicit=((scenario*0x9e3779b9U)>>( 2 ))&1;
 options.foldCommentMultiLine=((scenario*0x9e3779b9U)>>( 3 ))&1;
 options.foldCommentMultiline=((scenario*0x9e3779b9U)>>( 4 ))&1;
 options.foldCommentStream=((scenario*0x9e3779b9U)>>( 5 ))&1;
 options.foldCompact=((scenario*0x9e3779b9U)>>( 6 ))&1;
 options.foldDocstring=((scenario*0x9e3779b9U)>>( 7 ))&1;
 options.foldExplicitAnywhere=((scenario*0x9e3779b9U)>>( 8 ))&1;
 options.foldExplicitEnd=(scenario & 512)?"/*end*/":"";
 options.foldExplicitStart=(scenario & 1024)?"/*start*/":"";
 options.foldHTML=((scenario*0x9e3779b9U)>>( 11 ))&1;
 options.foldHTMLPreprocessor=((scenario*0x9e3779b9U)>>( 12 ))&1;
 options.foldHeredoc=((scenario*0x9e3779b9U)>>( 13 ))&1;
 options.foldImports=((scenario*0x9e3779b9U)>>( 14 ))&1;
 options.foldPreprocessor=((scenario*0x9e3779b9U)>>( 15 ))&1;
 options.foldPreprocessorAtElse=((scenario*0x9e3779b9U)>>( 16 ))&1;
 options.foldQuotes=((scenario*0x9e3779b9U)>>( 17 ))&1;
 options.foldSyntaxBased=((scenario*0x9e3779b9U)>>( 18 ))&1;
 options.foldXmlAtTagOpen=((scenario*0x9e3779b9U)>>( 19 ))&1;
 options.hashquotedStrings=((scenario*0x9e3779b9U)>>( 20 ))&1;
 options.highlightLexerror=((scenario*0x9e3779b9U)>>( 21 ))&1;
 options.highlightTypeannotation=((scenario*0x9e3779b9U)>>( 22 ))&1;
 options.identifiersAllowDollars=((scenario*0x9e3779b9U)>>( 23 ))&1;
 options.identifiersAllowHashes=((scenario*0x9e3779b9U)>>( 0 ))&1;
 options.isDjango=((scenario*0x9e3779b9U)>>( 1 ))&1;
 options.isMako=((scenario*0x9e3779b9U)>>( 2 ))&1;
 options.keywords2NoSubIdentifiers=((scenario*0x9e3779b9U)>>( 3 ))&1;
 options.nestedBackticks=((scenario*0x9e3779b9U)>>( 4 ))&1;
 options.specialParameter=(scenario & 32)?"/*end*/":"";
 options.stringsOverNewline=((scenario*0x9e3779b9U)>>( 6 ))&1;
 options.stylingInsideBackticks=((scenario*0x9e3779b9U)>>( 7 ))&1;
 options.stylingInsideHeredoc=((scenario*0x9e3779b9U)>>( 8 ))&1;
 options.stylingInsideParameter=((scenario*0x9e3779b9U)>>( 9 ))&1;
 options.stylingInsideString=((scenario*0x9e3779b9U)>>( 10 ))&1;
 options.stylingWithinPreprocessor=((scenario*0x9e3779b9U)>>( 11 ))&1;
 options.trackPreprocessor=((scenario*0x9e3779b9U)>>( 12 ))&1;
 options.triplequotedStrings=((scenario*0x9e3779b9U)>>( 13 ))&1;
 options.unicodeIdentifiers=((scenario*0x9e3779b9U)>>( 14 ))&1;
 options.updatePreprocessor=((scenario*0x9e3779b9U)>>( 15 ))&1;
 options.verbatimStringsAllowEscapes=((scenario*0x9e3779b9U)>>( 16 ))&1;
 options.whingeLevel=int(scenario%19)-7;
 script=scenario&1;Tacl=scenario&2;fold=scenario&4;
}

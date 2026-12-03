use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).expect("Windows source before input tables");
    replace(&mut source, output);
    fs::write(path, source).expect("Windows input table source");
}
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, body) in [
        (
            "UINT CodePageFromCharSet(CharacterSet characterSet, UINT documentCodePage) noexcept",
            "UINT CodePageFromCharSet(CharacterSet characterSet,UINT documentCodePage) noexcept {return notex_windows_code_page(static_cast<int>(characterSet),documentCodePage);}",
        ),
        (
            "Message SciMessageFromEM(unsigned int iMessage) noexcept",
            "Message SciMessageFromEM(unsigned int iMessage) noexcept {return static_cast<Message>(notex_windows_edit_message(iMessage));}",
        ),
        (
            "constexpr bool IsVisualCharacter(wchar_t charCode) noexcept",
            "bool IsVisualCharacter(wchar_t charCode) noexcept {return notex_windows_visual_character(static_cast<unsigned short>(charCode));}",
        ),
        (
            "bool ScintillaWin::KoreanIME() noexcept",
            "bool ScintillaWin::KoreanIME() noexcept {return notex_windows_korean_ime(InputCodePage());}",
        ),
        (
            "std::vector<int> MapImeIndicators(std::vector<BYTE> inputStyle)",
            "std::vector<int> MapImeIndicators(std::vector<BYTE> inputStyle) {std::vector<int> mapped(inputStyle.size(),IndicatorUnknown);notex_windows_ime_indicators(inputStyle.data(),inputStyle.size(),mapped.data(),IndicatorInput,IndicatorTarget,IndicatorConverted,IndicatorUnknown);return mapped;}",
        ),
        ("int InputCodePage() noexcept", INPUT),
    ] {
        let start = source.find(signature).expect("Windows input table method");
        let end = start
            + source[start..]
                .find("\n}\n")
                .expect("Windows input table end")
            + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        source.replace_range(start..end, body);
        ported.push_str(body);
        ported.push('\n');
    }
    let start = source
        .find("int InputCodePage()")
        .expect("Windows input declarations");
    source.insert_str(start, DECLARATIONS);
    fs::write(
        output.join("notex_reference_windows_input_tables.inc"),
        original,
    )
    .expect("input tables reference");
    fs::write(
        output.join("notex_windows_input_tables_adapter.inc"),
        ported,
    )
    .expect("input tables adapter");
}
const INPUT: &str = r#"
int InputCodePage() noexcept {
 struct Context {char codePage[10];};Context context{};
 const auto native=[](void *opaque,int op,int *value)noexcept{auto &c=*static_cast<Context *>(opaque);if(op==0){const HKL locale=::GetKeyboardLayout(0);return ::GetLocaleInfoA(MAKELCID(LOWORD(locale),SORT_DEFAULT),LOCALE_IDEFAULTANSICODEPAGE,c.codePage,sizeof(c.codePage))!=0;}*value=atoi(c.codePage);return true;};
 return notex_windows_input_code_page(&context,native);
}
"#;
const DECLARATIONS: &str = r#"
static_assert(static_cast<int>(CharacterSet::Ansi)==0&&static_cast<int>(CharacterSet::Default)==1&&static_cast<int>(CharacterSet::Baltic)==186&&static_cast<int>(CharacterSet::ChineseBig5)==136&&static_cast<int>(CharacterSet::EastEurope)==238&&static_cast<int>(CharacterSet::GB2312)==134&&static_cast<int>(CharacterSet::Greek)==161&&static_cast<int>(CharacterSet::Hangul)==129&&static_cast<int>(CharacterSet::Mac)==77&&static_cast<int>(CharacterSet::Oem)==255&&static_cast<int>(CharacterSet::Russian)==204&&static_cast<int>(CharacterSet::ShiftJis)==128&&static_cast<int>(CharacterSet::Turkish)==162&&static_cast<int>(CharacterSet::Johab)==130&&static_cast<int>(CharacterSet::Hebrew)==177&&static_cast<int>(CharacterSet::Arabic)==178&&static_cast<int>(CharacterSet::Vietnamese)==163&&static_cast<int>(CharacterSet::Thai)==222&&static_cast<int>(CharacterSet::Iso8859_15)==1000&&codePageWindowsLatin==1252);
static_assert(EM_CANPASTE==1074&&EM_CANUNDO==198&&EM_EMPTYUNDOBUFFER==205&&EM_FINDTEXTEX==1103&&EM_FORMATRANGE==1081&&EM_GETFIRSTVISIBLELINE==206&&EM_GETLINECOUNT==186&&EM_GETSELTEXT==1086&&EM_GETTEXTRANGE==1099&&EM_HIDESELECTION==1087&&EM_LINEINDEX==187&&EM_LINESCROLL==182&&EM_REPLACESEL==194&&EM_SCROLLCARET==183&&EM_SETREADONLY==207&&WM_CLEAR==771&&WM_COPY==769&&WM_CUT==768&&WM_SETTEXT==12&&WM_PASTE==770&&WM_UNDO==772);
static_assert(static_cast<int>(Message::CanPaste)==2173&&static_cast<int>(Message::CanUndo)==2174&&static_cast<int>(Message::EmptyUndoBuffer)==2175&&static_cast<int>(Message::FindText)==2150&&static_cast<int>(Message::FormatRange)==2151&&static_cast<int>(Message::GetFirstVisibleLine)==2152&&static_cast<int>(Message::GetLineCount)==2154&&static_cast<int>(Message::GetSelText)==2161&&static_cast<int>(Message::GetTextRange)==2162&&static_cast<int>(Message::HideSelection)==2163&&static_cast<int>(Message::PositionFromLine)==2167&&static_cast<int>(Message::LineScroll)==2168&&static_cast<int>(Message::ReplaceSel)==2170&&static_cast<int>(Message::ScrollCaret)==2169&&static_cast<int>(Message::SetReadOnly)==2171&&static_cast<int>(Message::Clear)==2180&&static_cast<int>(Message::Copy)==2178&&static_cast<int>(Message::Cut)==2177&&static_cast<int>(Message::SetText)==2181&&static_cast<int>(Message::Paste)==2179&&static_cast<int>(Message::Undo)==2176&&ATTR_INPUT==0&&ATTR_TARGET_CONVERTED==1&&ATTR_TARGET_NOTCONVERTED==3&&ATTR_CONVERTED==2);
extern "C" UINT notex_windows_code_page(int,UINT) noexcept;
extern "C" int notex_windows_edit_message(unsigned int) noexcept;
extern "C" bool notex_windows_visual_character(unsigned short) noexcept;
extern "C" bool notex_windows_korean_ime(int) noexcept;
extern "C" void notex_windows_ime_indicators(const BYTE *,size_t,int *,int,int,int,int) noexcept;
extern "C" int notex_windows_input_code_page(void *,bool (*)(void *,int,int *) noexcept) noexcept;
"#;

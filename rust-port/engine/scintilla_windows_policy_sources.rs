use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn prepare(repository: &Path, output: &Path) -> PathBuf {
    let mut source = fs::read_to_string(repository.join("scintilla/win32/ScintillaWin.cxx"))
        .expect("ScintillaWin source")
        .replace("\r\n", "\n");
    replace(&mut source, output);
    let path = output.join("notex_scintilla_windows.cxx");
    fs::write(&path, source).expect("ScintillaWin adapter");
    path
}
pub fn replace(source: &mut String, output: &Path) {
    let mut original = String::new();
    let mut ported = DECLARATIONS.to_owned();
    for (signature, body) in [
        (
            "constexpr bool KeyboardIsNumericKeypadFunction(uptr_t wParam, sptr_t lParam)",
            "bool KeyboardIsNumericKeypadFunction(uptr_t wParam,sptr_t lParam) {return notex_windows_numeric_keypad(wParam,lParam);}",
        ),
        (
            "Keys KeyTranslate(uptr_t keyIn) noexcept",
            "Keys KeyTranslate(uptr_t keyIn) noexcept {return static_cast<Keys>(notex_windows_translate_key(keyIn));}",
        ),
        (
            "DWORD ScintillaWin::EffectFromState(DWORD grfKeyState) const noexcept",
            "DWORD ScintillaWin::EffectFromState(DWORD grfKeyState) const noexcept {return notex_windows_drop_effect(inDragDrop==DragDrop::dragging,grfKeyState);}",
        ),
        (
            "HorizontalScrollRange ScintillaWin::GetHorizontalScrollRange() const",
            "HorizontalScrollRange ScintillaWin::GetHorizontalScrollRange() const {const PRectangle rectangle=GetTextRectangle();const auto range=notex_windows_horizontal_range(rectangle.Width(),scrollWidth,horizontalScrollBarVisible,Wrapping());return {range.page,range.document};}",
        ),
        (
            "void ScintillaWin::HorizontalScrollToClamped(int xPos)",
            "void ScintillaWin::HorizontalScrollToClamped(int xPos) {const HorizontalScrollRange range=GetHorizontalScrollRange();HorizontalScrollTo(notex_windows_horizontal_clamp(xPos,range.pageWidth,range.documentWidth));}",
        ),
        (
            "bool ScintillaWin::DragThreshold(Point ptStart, Point ptNow)",
            "bool ScintillaWin::DragThreshold(Point ptStart,Point ptNow) {const auto metric=[](const void *opaque,bool x)noexcept{return SystemMetricsForDpi(x?SM_CXDRAG:SM_CYDRAG,static_cast<const ScintillaWin *>(opaque)->dpi);};return notex_windows_drag_threshold(this,metric,ptStart.x,ptStart.y,ptNow.x,ptNow.y);}",
        ),
    ] {
        let start = source.find(signature).expect("Windows policy method");
        let end = start + source[start..].find("\n}\n").expect("Windows policy end") + 2;
        original.push_str(&source[start..end]);
        original.push('\n');
        source.replace_range(start..end, body);
        ported.push_str(body);
        ported.push('\n');
    }
    let start = source
        .find("bool KeyboardIsNumericKeypadFunction(")
        .expect("Windows policy declarations");
    source.insert_str(start, DECLARATIONS);
    fs::write(output.join("notex_reference_windows_policy.inc"), original)
        .expect("Windows policy reference");
    fs::write(output.join("notex_windows_policy_adapter.inc"), ported)
        .expect("Windows policy adapter");
}
const DECLARATIONS: &str = r#"
static_assert(static_cast<int>(Keys::Down)==300&&static_cast<int>(Keys::Up)==301&&static_cast<int>(Keys::Left)==302&&static_cast<int>(Keys::Right)==303&&static_cast<int>(Keys::Home)==304&&static_cast<int>(Keys::End)==305&&static_cast<int>(Keys::Prior)==306&&static_cast<int>(Keys::Next)==307&&static_cast<int>(Keys::Delete)==308&&static_cast<int>(Keys::Insert)==309&&static_cast<int>(Keys::Escape)==7&&static_cast<int>(Keys::Back)==8&&static_cast<int>(Keys::Tab)==9&&static_cast<int>(Keys::Return)==13&&static_cast<int>(Keys::Add)==310&&static_cast<int>(Keys::Subtract)==311&&static_cast<int>(Keys::Divide)==312&&static_cast<int>(Keys::Win)==313&&static_cast<int>(Keys::RWin)==314&&static_cast<int>(Keys::Menu)==315);
struct NotexWindowsHorizontalRange {int page,document;};
extern "C" int notex_windows_translate_key(uptr_t) noexcept;
extern "C" bool notex_windows_numeric_keypad(uptr_t,sptr_t) noexcept;
extern "C" DWORD notex_windows_drop_effect(bool,DWORD) noexcept;
extern "C" NotexWindowsHorizontalRange notex_windows_horizontal_range(double,int,bool,bool) noexcept;
extern "C" int notex_windows_horizontal_clamp(int,int,int) noexcept;
extern "C" bool notex_windows_drag_threshold(const void *,int (*)(const void *,bool) noexcept,double,double,double,double) noexcept;
"#;

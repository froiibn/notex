#define NOMINMAX
#include <windows.h>
#include <imm.h>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#undef Scintilla
namespace NotexWindowsImeBasicFixtureState {using Event=std::tuple<int,int64_t,int64_t,std::string>;std::vector<Event> events;std::function<void(int)> hook;bool valid=true,converted=true,escape=true;std::wstring composition=L"ab";void Tick(int op,int64_t a=0,int64_t b=0,std::string text={},bool fail=true){events.emplace_back(op,a,b,std::move(text));if(fail&&hook)hook(op);}}
LRESULT NotexWindowsImeBasicDefWindowProc(HWND,UINT msg,WPARAM w,LPARAM l){NotexWindowsImeBasicFixtureState::Tick(30,msg,static_cast<int64_t>(w));return l+77;}
HKL NotexWindowsImeBasicGetKeyboardLayout(DWORD id)noexcept{NotexWindowsImeBasicFixtureState::Tick(31,id,0,{},false);return reinterpret_cast<HKL>(0x412);}
#undef DefWindowProc
#define DefWindowProc NotexWindowsImeBasicDefWindowProc
#define GetKeyboardLayout NotexWindowsImeBasicGetKeyboardLayout
namespace Sci {using Position=ptrdiff_t;}
using uptr_t=uintptr_t;using sptr_t=intptr_t;
namespace NotexWindowsImeBasicFixture {
using namespace NotexWindowsImeBasicFixtureState;using namespace NotexReferenceScintilla::Internal;
enum class CharacterSource {DirectInput=0,TentativeInput=1,ImeResult=2};
struct Point {double x=0,y=0;};
std::string Raw(std::wstring_view value){return {reinterpret_cast<const char *>(value.data()),value.size()*sizeof(wchar_t)};}
std::string StringEncode(std::wstring_view value,int page){Tick(6,page,value.size(),Raw(value));return Raw(value);}
std::wstring StringDecode(std::string_view value,int page){Tick(7,page,value.size());return std::wstring(value.size(),L'\u4e00');}
namespace HanjaDict {bool GetHangulOfHanja(std::wstring &value){Tick(8,value.size());if(converted&&!value.empty())value[0]=L'\uac00';return converted;}}
class IMContext {bool active;public:explicit IMContext(HWND)noexcept:active(valid){Tick(0,active,0,{},false);}~IMContext(){if(active)Tick(1,0,0,{},false);}explicit operator bool()const noexcept{return active;}std::wstring GetCompositionString(DWORD kind)const{Tick(2,kind);return composition;}void SetCompositionWindow(Point p)const noexcept{Tick(3,static_cast<int64_t>(p.x),static_cast<int64_t>(p.y),{},false);}void SetCompositionFont(int style,int index,UINT dpi)const{Tick(4,style,index);Tick(5,dpi);}LRESULT Escape(HKL,UINT mode,void *)const noexcept{Tick(9,mode,0,{},false);return escape;}};
struct StubPosition {Sci::Position value=0;Sci::Position Position()const noexcept{return value;}};
struct Range {Sci::Position start=2,length=3;StubPosition Start()const noexcept{return {start};}Sci::Position Length()const noexcept{return length;}};
struct Selection {Range main;size_t count=1;bool empty=false;Range RangeMain()const noexcept{return main;}Sci::Position MainCaret()const noexcept{return main.start;}size_t Count()const noexcept{return count;}bool Empty()const noexcept{return empty;}};
struct Doc {int units=2,charLength=2,depth=0;void TentativeUndo(){Tick(10);}int StyleIndexAt(Sci::Position p)const noexcept{Tick(11,p,0,{},false);return 3;}Sci::Position CountUTF16(Sci::Position a,Sci::Position b)const noexcept{Tick(12,a,b,{},false);return units;}int LenChar(Sci::Position p)const noexcept{Tick(13,p,0,{},false);return charLength;}void BeginUndoAction()noexcept{++depth;Tick(14,depth,0,{},false);}void EndUndoAction()noexcept{Tick(15,depth,0,{},false);--depth;}};
class UndoGroup{Doc *d;public:explicit UndoGroup(Doc *p)noexcept:d(p){d->BeginUndoAction();}~UndoGroup(){d->EndUndoAction();}};
struct Base {Doc document;Doc *pdoc=&document;Selection sel;struct{bool active=true;}caret;struct{bool imeCaretBlockOverride=true;}view;int vs=17,page=932;UINT dpi=144;bool stylesValid=true;Sci::Position current=3;HWND MainHWND()const noexcept{return nullptr;}int CodePageOfDocument()const noexcept{Tick(16,page,0,{},false);return page;}Point PointMainCaret()const noexcept{return {static_cast<double>(current),7};}void InsertCharacter(const std::string &value,CharacterSource source){Tick(17,static_cast<int>(source),value.size(),value);current+=value.size();}void DropCaret(){Tick(18);caret.active=false;}void ShowCaretAtCurrentPosition(){Tick(19);}std::string RangeText(Sci::Position start,Sci::Position end)const{Tick(20,start,end);return std::string(static_cast<size_t>(end-start),'x');}void ClearSelection(){Tick(21);}void InsertPaste(const std::string &text){Tick(22,text.size(),0,text);}Sci::Position CurrentPosition()const noexcept{return current;}void SetCandidateWindowPos(const IMContext &){Tick(23,current);}void SetSelection(Sci::Position start,Sci::Position end){Tick(24,start,end);sel.main={start,end-start};}};
#define DECLARE_WINDOW struct ScintillaWin:Base {void AddWString(std::wstring_view,CharacterSource);sptr_t HandleCompositionWindowed(uptr_t,sptr_t);void ImeStartComposition();void ImeEndComposition();void SelectionToHangul();void EscapeHanja();void ToggleHanja();};
namespace Original {DECLARE_WINDOW
#include "notex_reference_windows_ime_basic.inc"
}
namespace Port {DECLARE_WINDOW
#include "notex_windows_ime_basic_adapter.inc"
}
struct Result {std::vector<Event> events;std::vector<int64_t> fields;std::string error;bool operator==(const Result &b)const{return events==b.events&&fields==b.fields&&error==b.error;}};
template<class D>Result Run(int mode,int flags,int length,int variant,int action,int failure){D d;Result r;d.caret.active=flags&1;d.stylesValid=flags&2;valid=flags&4;converted=flags&8;escape=flags&16;d.sel.empty=flags&32;d.sel.count=flags&64?2:1;d.document.units=length;d.document.charLength=length;
	const std::wstring values[]={L"",L"abc",L"\U0001f600x",std::wstring{wchar_t(0xdc00),wchar_t(0xd800),L'k'},std::wstring{wchar_t(0xd800)},L"\ud55c\uae00"};composition=values[variant];events.clear();int count=0;hook=[&](int op){if(count++==failure)throw std::runtime_error("IME");if(action==1&&op==8)d.page=1252;if(action==2&&op==17)d.page=1252;};
	sptr_t result=0;try{switch(mode){case 0:d.AddWString(composition,flags&1?CharacterSource::ImeResult:CharacterSource::DirectInput);break;case 1:result=d.HandleCompositionWindowed(123,flags&1?GCS_RESULTSTR:17);break;case 2:d.ImeStartComposition();break;case 3:d.ImeEndComposition();break;case 4:d.SelectionToHangul();break;case 5:d.EscapeHanja();break;case 6:d.ToggleHanja();break;}}catch(const std::exception &e){r.error=e.what();}
	r.events=events;r.fields={result,d.current,d.caret.active,d.view.imeCaretBlockOverride,d.document.depth,d.sel.main.start,d.sel.main.length};hook={};return r;
}
extern "C" bool notex_compare_windows_ime_basic_reference(){size_t cases=0;for(int mode=0;mode<7;++mode)for(int flags=0;flags<128;++flags)for(int length=0;length<5;++length)for(int variant=0;variant<6;++variant)for(int action=0;action<3;++action)for(int failure=-1;failure<9;++failure){if(!(Run<Original::ScintillaWin>(mode,flags,length,variant,action,failure)==Run<Port::ScintillaWin>(mode,flags,length,variant,action,failure))){std::fprintf(stderr,"basic IME mismatch %d %d %d %d %d %d\n",mode,flags,length,variant,action,failure);return false;}++cases;}std::printf("Windows basic IME/Hanja original differential passed: %zu cases\n",cases);return true;}
}

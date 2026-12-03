#define NOMINMAX
#include <windows.h>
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
namespace NotexWindowsPasteFixtureState {using Event=std::tuple<int,int64_t,int64_t,bool>;std::vector<Event> events;std::function<void(int)> hook;int flags=0,variant=0;bool opened=false;void EventCall(int op,int64_t a=0,int64_t b=0,bool fail=true){events.emplace_back(op,a,b,opened);if(hook&&fail)hook(op);}}
BOOL NotexWindowsPasteFixtureTestFormatAvailable(UINT format){NotexWindowsPasteFixtureState::EventCall(2,format);switch(format){case 46:return NotexWindowsPasteFixtureState::flags&4;case 47:return NotexWindowsPasteFixtureState::flags&8;case 44:return NotexWindowsPasteFixtureState::flags&16;case 13:return NotexWindowsPasteFixtureState::flags&128;}return FALSE;}
HANDLE NotexWindowsPasteFixtureTestGetClipboardData(UINT format){NotexWindowsPasteFixtureState::EventCall(3,format);return ((format==45&&(NotexWindowsPasteFixtureState::flags&32))||(format==13&&(NotexWindowsPasteFixtureState::flags&128)))?reinterpret_cast<HANDLE>(static_cast<uintptr_t>(format)):nullptr;}
#define IsClipboardFormatAvailable NotexWindowsPasteFixtureTestFormatAvailable
#define GetClipboardData NotexWindowsPasteFixtureTestGetClipboardData
namespace Sci {using Position=ptrdiff_t;}
namespace {
enum class MultiPaste{Once=0,Each=1};
class Clipboard{bool opened;public:explicit Clipboard(HWND)noexcept:opened(NotexWindowsPasteFixtureState::flags&1){NotexWindowsPasteFixtureState::EventCall(0,opened,0,false);NotexWindowsPasteFixtureState::opened=opened;}~Clipboard()noexcept{if(opened){NotexWindowsPasteFixtureState::EventCall(1,0,0,false);NotexWindowsPasteFixtureState::opened=false;}}explicit operator bool()const noexcept{return opened;}};
class GlobalMemory{uintptr_t handle=0;public:void *ptr=nullptr;explicit GlobalMemory(HANDLE h)noexcept:handle(reinterpret_cast<uintptr_t>(h)){NotexWindowsPasteFixtureState::EventCall(4,handle,0,false);static unsigned char type=2;static wchar_t text[]=L"text";type=NotexWindowsPasteFixtureState::variant==2?1:2;if(handle==45&&(NotexWindowsPasteFixtureState::flags&64))ptr=&type;if(handle==13&&(NotexWindowsPasteFixtureState::flags&256))ptr=text;}HANDLE Unlock()noexcept{NotexWindowsPasteFixtureState::EventCall(5,handle,0,false);const auto result=reinterpret_cast<HANDLE>(handle);handle=0;ptr=nullptr;return result;}SIZE_T Size()const noexcept{NotexWindowsPasteFixtureState::EventCall(6,handle,0,false);return NotexWindowsPasteFixtureState::variant==0?1:2;}explicit operator bool()const noexcept{return ptr!=nullptr;}};
struct Doc {int depth=0;void BeginUndoAction()noexcept{++depth;NotexWindowsPasteFixtureState::EventCall(10,depth,0,false);}void EndUndoAction()noexcept{NotexWindowsPasteFixtureState::EventCall(11,depth,0,false);--depth;}};
class UndoGroup{Doc *d;public:explicit UndoGroup(Doc *p)noexcept:d(p){d->BeginUndoAction();}~UndoGroup(){d->EndUndoAction();}};
struct SelectionText{std::string text;};struct Selection {bool empty=true;bool Empty()const noexcept{return empty;}};
struct Editor{bool canPaste=true;bool CanPaste(){NotexWindowsPasteFixtureState::EventCall(20);return canPaste;}};
struct Base:Editor{Doc document;Doc *pdoc=&document;Selection sel;MultiPaste multiPasteMode=MultiPaste::Once;UINT cfLineSelect=46,cfVSLineTag=47,cfColumnSelect=44,cfBorlandIDEBlockType=45;enum class PasteShape{stream=0,rectangular=1,line=2};bool SelectionEmpty()const noexcept{return sel.Empty();}HWND MainHWND()const noexcept{return nullptr;}void CopySelectionRange(SelectionText *text){NotexWindowsPasteFixtureState::EventCall(7);text->text="selected";}void CopyToClipboard(const SelectionText &text){NotexWindowsPasteFixtureState::EventCall(8,text.text.size());}std::string EncodeWString(std::wstring_view text){NotexWindowsPasteFixtureState::EventCall(9,text.size());return NotexWindowsPasteFixtureState::variant==2?std::string():std::string("utf8");}void ClearSelection(bool each){NotexWindowsPasteFixtureState::EventCall(12,each);}void InsertPasteShape(const std::string &text,PasteShape shape){NotexWindowsPasteFixtureState::EventCall(13,text.size(),static_cast<int>(shape));}void Redraw(){NotexWindowsPasteFixtureState::EventCall(14);}};
#define DECLARE_WINDOW struct ScintillaWin:Base {void Copy();bool CanPaste();void Paste();};
namespace Original {DECLARE_WINDOW
#include "notex_reference_windows_paste.inc"
}
namespace Port {DECLARE_WINDOW
#include "notex_windows_paste_adapter.inc"
}
struct Result {std::vector<NotexWindowsPasteFixtureState::Event> events;std::string error;bool result=false,opened=false;int depth=0;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&result==b.result&&opened==b.opened&&depth==b.depth;}};
template<class D>Result Run(int mode,int flags,int variant,int action,int failure){D d;Result r;NotexWindowsPasteFixtureState::flags=flags;NotexWindowsPasteFixtureState::variant=variant;NotexWindowsPasteFixtureState::opened=false;NotexWindowsPasteFixtureState::events.clear();d.sel.empty=flags&2;d.canPaste=flags&64;d.multiPasteMode=flags&512?MultiPaste::Each:MultiPaste::Once;int count=0;NotexWindowsPasteFixtureState::hook=[&](int op){if(count++==failure)throw std::runtime_error("paste");if(action==1&&op==9)d.multiPasteMode=MultiPaste::Each;if(action==2&&op==2)NotexWindowsPasteFixtureState::flags|=16;};try{if(mode==0)d.Paste();if(mode==1)d.Copy();if(mode==2)r.result=d.CanPaste();}catch(const std::exception &e){r.error=e.what();}r.events=NotexWindowsPasteFixtureState::events;r.opened=NotexWindowsPasteFixtureState::opened;r.depth=d.document.depth;NotexWindowsPasteFixtureState::hook={};return r;}
}
extern "C" bool notex_compare_windows_paste_reference(){size_t cases=0;for(int mode=0;mode<3;++mode)for(int flags=0;flags<1024;++flags)for(int variant=0;variant<3;++variant)for(int action=0;action<3;++action)for(int failure=-1;failure<13;++failure){if(!(Run<Original::ScintillaWin>(mode,flags,variant,action,failure)==Run<Port::ScintillaWin>(mode,flags,variant,action,failure))){std::fprintf(stderr,"paste mismatch %d %d %d %d %d\n",mode,flags,variant,action,failure);return false;}++cases;}std::printf("Windows copy/paste original differential passed: %zu cases\n",cases);return true;}

#define NOMINMAX
#include <windows.h>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <map>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
namespace NotexWindowsClipboardFixtureState {using Event=std::tuple<int,int64_t,int64_t>;std::vector<Event> events;std::map<size_t,std::vector<unsigned char>> memory;std::vector<std::pair<UINT,size_t>> transferred;std::function<void(int)> hook;bool open=true,opened=false,alloc=true,borland=true;size_t next=1;void EventCall(int op,int64_t a=0,int64_t b=0,bool fail=true){events.emplace_back(op,a,b);if(fail&&hook)hook(op);}}
BOOL NotexWindowsClipboardFixtureTestEmptyClipboard(){NotexWindowsClipboardFixtureState::EventCall(1);return TRUE;}
HANDLE NotexWindowsClipboardFixtureTestSetClipboardData(UINT format,HANDLE handle){NotexWindowsClipboardFixtureState::EventCall(6,format,reinterpret_cast<intptr_t>(handle));NotexWindowsClipboardFixtureState::transferred.emplace_back(format,reinterpret_cast<size_t>(handle));return handle;}
#define EmptyClipboard NotexWindowsClipboardFixtureTestEmptyClipboard
#define SetClipboardData NotexWindowsClipboardFixtureTestSetClipboardData
namespace {
struct SelectionText {std::string text="abc";bool rectangular=false,lineCopy=false;int characterSet=3,codePage=932;std::string_view AsViewWithTerminator()const{NotexWindowsClipboardFixtureState::EventCall(8,text.size(),0,false);return {text.c_str(),text.size()+1};}};
class GlobalMemory {size_t handle=0;public:void *ptr=nullptr;void Allocate(size_t bytes)noexcept{NotexWindowsClipboardFixtureState::EventCall(2,bytes,0,false);if((bytes==1&&!NotexWindowsClipboardFixtureState::borland)||(bytes!=1&&!NotexWindowsClipboardFixtureState::alloc))return;handle=NotexWindowsClipboardFixtureState::next++;auto &storage=NotexWindowsClipboardFixtureState::memory[handle];storage.resize(bytes);ptr=bytes?storage.data():nullptr;}HANDLE Unlock()noexcept{NotexWindowsClipboardFixtureState::EventCall(5,handle,0,false);auto result=reinterpret_cast<HANDLE>(handle);handle=0;ptr=nullptr;return result;}void SetClip(UINT format){::SetClipboardData(format,Unlock());}explicit operator bool()const noexcept{return ptr!=nullptr;}size_t Id()const noexcept{return handle;}};
class Clipboard{bool opened;public:explicit Clipboard(HWND)noexcept:opened(NotexWindowsClipboardFixtureState::open){NotexWindowsClipboardFixtureState::EventCall(0,opened,0,false);NotexWindowsClipboardFixtureState::opened=opened;}~Clipboard()noexcept{if(opened){NotexWindowsClipboardFixtureState::EventCall(7,0,0,false);NotexWindowsClipboardFixtureState::opened=false;}}explicit operator bool()const noexcept{return opened;}};
size_t UTF16Length(std::string_view view)noexcept{NotexWindowsClipboardFixtureState::EventCall(9,view.size(),0,false);return view.size();}
size_t UTF16FromUTF8(std::string_view view,wchar_t *out,size_t units){NotexWindowsClipboardFixtureState::EventCall(3,units);for(size_t i=0;i<units;++i)out[i]=i<view.size()?static_cast<unsigned char>(view[i]):0;return units;}
UINT CodePageFromCharSet(int set,int page)noexcept{NotexWindowsClipboardFixtureState::EventCall(10,set,page,false);return page+set;}
int WideCharLenFromMultiByte(UINT page,std::string_view view)noexcept{NotexWindowsClipboardFixtureState::EventCall(11,page,view.size(),false);return static_cast<int>(view.size()+page%3);}
int WideCharFromMultiByte(UINT page,std::string_view view,wchar_t *out,ptrdiff_t units)noexcept{NotexWindowsClipboardFixtureState::EventCall(12,page,units,false);for(ptrdiff_t i=0;i<units;++i)out[i]=i<static_cast<ptrdiff_t>(view.size())?static_cast<unsigned char>(view[static_cast<size_t>(i)]):0;return static_cast<int>(units);}
struct Base {bool unicode=true;UINT cfColumnSelect=44,cfBorlandIDEBlockType=45,cfLineSelect=46,cfVSLineTag=47;bool IsUnicodeMode()const noexcept{return unicode;}HWND MainHWND()const noexcept{return nullptr;}};
#define DECLARE_WINDOW struct ScintillaWin:Base {void CopyToGlobal(GlobalMemory &,const SelectionText &);void CopyToClipboard(const SelectionText &);};
namespace Original {DECLARE_WINDOW
#include "notex_reference_windows_clipboard.inc"
}
namespace Port {DECLARE_WINDOW
#include "notex_windows_clipboard_adapter.inc"
}
struct Result{std::vector<NotexWindowsClipboardFixtureState::Event> events;std::map<size_t,std::vector<unsigned char>> memory;std::vector<std::pair<UINT,size_t>> transferred;std::string error;bool opened=false;size_t directId=0;bool directPointer=false;bool operator==(const Result &b)const{return events==b.events&&memory==b.memory&&transferred==b.transferred&&error==b.error&&opened==b.opened&&directId==b.directId&&directPointer==b.directPointer;}};
template<class D>Result Run(int mode,int flags,int action,int failure){D d;SelectionText selection;d.unicode=flags&1;selection.rectangular=flags&2;selection.lineCopy=flags&4;if(flags&8)selection.text.clear();NotexWindowsClipboardFixtureState::open=flags&16;NotexWindowsClipboardFixtureState::alloc=flags&32;NotexWindowsClipboardFixtureState::borland=flags&64;NotexWindowsClipboardFixtureState::opened=false;NotexWindowsClipboardFixtureState::next=1;NotexWindowsClipboardFixtureState::events.clear();NotexWindowsClipboardFixtureState::memory.clear();NotexWindowsClipboardFixtureState::transferred.clear();int count=0;NotexWindowsClipboardFixtureState::hook=[&](int op){if(count++==failure)throw std::runtime_error("clipboard");if(op==6&&action==1){selection.rectangular=true;selection.lineCopy=true;}if(op==6&&action==2){selection.rectangular=false;selection.lineCopy=false;}};
	Result r;GlobalMemory direct;try{if(mode==0)d.CopyToGlobal(direct,selection);else d.CopyToClipboard(selection);}catch(const std::exception &e){r.error=e.what();}r.events=NotexWindowsClipboardFixtureState::events;r.memory=NotexWindowsClipboardFixtureState::memory;r.transferred=NotexWindowsClipboardFixtureState::transferred;r.opened=NotexWindowsClipboardFixtureState::opened;r.directId=direct.Id();r.directPointer=static_cast<bool>(direct);NotexWindowsClipboardFixtureState::hook={};return r;
}
}
extern "C" bool notex_compare_windows_clipboard_reference(){size_t cases=0;for(int mode=0;mode<2;++mode)for(int flags=0;flags<128;++flags)for(int action=0;action<3;++action)for(int failure=-1;failure<8;++failure){if(!(Run<Original::ScintillaWin>(mode,flags,action,failure)==Run<Port::ScintillaWin>(mode,flags,action,failure))){std::fprintf(stderr,"clipboard mismatch %d %d %d %d\n",mode,flags,action,failure);return false;}++cases;}std::printf("Windows clipboard transfer original differential passed: %zu cases\n",cases);return true;}

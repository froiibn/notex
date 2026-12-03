#define NOMINMAX
#include <windows.h>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <utility>
#include <vector>
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#undef Scintilla
namespace NotexWindowsMessageKeyFixtureState{std::function<ptrdiff_t(int,ptrdiff_t,ptrdiff_t)> call;}
LRESULT NotexWindowsMessageKeyDef(HWND,UINT message,WPARAM w,LPARAM l){NotexWindowsMessageKeyFixtureState::call(0,message,w);return l^0x1234;}
#undef DefWindowProc
#define DefWindowProc NotexWindowsMessageKeyDef
namespace NotexWindowsMessageKeyFixture{
using uptr_t=uintptr_t;using sptr_t=intptr_t;using namespace NotexReferenceScintilla::Internal;
enum class Keys:int{};enum class KeyMod:int{};enum class CharacterSource{DirectInput};
bool KeyboardIsKeyDown(int key){return NotexWindowsMessageKeyFixtureState::call(1,key,0)!=0;}
bool KeyboardIsNumericKeypadFunction(uptr_t key,sptr_t l){NotexWindowsMessageKeyFixtureState::call(2,key,l);return key==VK_INSERT&&(l&(1<<24))==0;}
Keys KeyTranslate(uptr_t key){NotexWindowsMessageKeyFixtureState::call(3,key,0);return static_cast<Keys>(key&255);}
KeyMod ModifierFlags(bool s,bool c,bool a){return static_cast<KeyMod>(int(s)|(int(c)<<1)|(int(a)<<2));}
bool IsVisualCharacter(wchar_t c){return c>127||(c>=32&&c!=127);}
struct Base{bool lastKeyDownConsumed=false;wchar_t lastHighSurrogateChar=0;std::vector<std::wstring> text;HWND MainHWND()const{return nullptr;}int KeyDownWithModifiers(Keys key,KeyMod mods,bool *consumed){const auto value=NotexWindowsMessageKeyFixtureState::call(4,static_cast<int>(key),static_cast<int>(mods));*consumed=(value&1)!=0;return static_cast<int>(value>>1);}void HideCursorIfPreferred(){NotexWindowsMessageKeyFixtureState::call(5,0,0);}void AddWString(std::wstring_view value,CharacterSource){NotexWindowsMessageKeyFixtureState::call(6,value.size(),value.empty()?0:value[0]);text.emplace_back(value);}};
#define DECLARE_KEY struct ScintillaWin:Base{sptr_t KeyMessage(unsigned int,uptr_t,sptr_t);};
namespace Original{DECLARE_KEY
#include "notex_reference_windows_message_key.inc"
}
namespace Port{DECLARE_KEY
#include "notex_windows_message_key_adapter.inc"
}
struct Result{std::vector<std::tuple<int,ptrdiff_t,ptrdiff_t>> events;std::vector<std::wstring> text;std::string error;sptr_t result=0;bool consumed=false;wchar_t high=0;bool operator==(const Result &b)const{return events==b.events&&text==b.text&&error==b.error&&result==b.result&&consumed==b.consumed&&high==b.high;}};
template<class D>Result Run(UINT message,uptr_t w,sptr_t l,int flags,wchar_t high,int fault){D d;Result r;d.lastKeyDownConsumed=flags&1;d.lastHighSurrogateChar=high;NotexWindowsMessageKeyFixtureState::call=[&](int op,ptrdiff_t a,ptrdiff_t b)->ptrdiff_t{r.events.emplace_back(op,a,b);if(op==fault)throw std::runtime_error("key input operation");if(op==1)return (a==VK_MENU&&flags&2)||(a==VK_CONTROL&&flags&4)||(a==VK_SHIFT&&flags&8);if(op==4){d.lastHighSurrogateChar=flags&16?0:high;return flags>>5;}if(op==6&&flags&16)d.lastHighSurrogateChar=0xdbff;return 0;};try{r.result=d.KeyMessage(message,w,l);}catch(const std::exception &e){r.error=e.what();}r.text=d.text;r.consumed=d.lastKeyDownConsumed;r.high=d.lastHighSurrogateChar;return r;}
extern "C" bool notex_compare_windows_message_key_reference(){size_t cases=0;
 for(UINT message:{UINT(0),UINT(WM_SYSKEYDOWN),UINT(WM_KEYDOWN),UINT(WM_KEYUP),UINT(WM_CHAR),UINT(WM_UNICHAR)})for(uptr_t key:{uptr_t(0),uptr_t(9),uptr_t(13),uptr_t(65),uptr_t(VK_INSERT),uptr_t(0x7f),uptr_t(0xd800),uptr_t(0xdfff),uptr_t(0xffff),uptr_t(0x1f4a9),uptr_t(0x110000),uptr_t(1)<<34})for(sptr_t l:{sptr_t(0),sptr_t(1)<<24,sptr_t(-1)})for(int flags=0;flags<256;flags+=3)for(wchar_t high:{wchar_t(0),wchar_t(0xd83d)})for(int fault:{-1,4,6}){if(!(Run<Original::ScintillaWin>(message,key,l,flags,high,fault)==Run<Port::ScintillaWin>(message,key,l,flags,high,fault))){std::fprintf(stderr,"key message mismatch message=%x key=%llu l=%lld flags=%d high=%u fault=%d\n",message,(unsigned long long)key,(long long)l,flags,unsigned(high),fault);return false;}++cases;}
 for(uptr_t character=0;character<65536;++character)for(int flags:{0,1})for(wchar_t high:{wchar_t(0),wchar_t(0xd83d)}){if(!(Run<Original::ScintillaWin>(WM_CHAR,character,0,flags,high,-1)==Run<Port::ScintillaWin>(WM_CHAR,character,0,flags,high,-1)))return false;++cases;}
 std::printf("Windows key/Unicode message original differential passed: %zu cases\n",cases);return true;}
}

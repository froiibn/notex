#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <array>
#include <tuple>
#include "notex_editor_dispatch_headers.inc"
extern "C" void notex_editor_defaults(int64_t*)noexcept;
extern "C" void notex_editor_clock_defaults(bool,int64_t*)noexcept;
extern "C" uint64_t notex_editor_slop(uintptr_t,intptr_t)noexcept;
extern "C" int32_t notex_editor_key_field(uintptr_t,bool)noexcept;
namespace NativeEditorDefaultsReference {
using namespace Scintilla;using namespace Scintilla::Internal;
#if !defined(NOTEX_EDITOR_DEFAULTS_SCALAR_ONLY)
class DefaultsEditor final:public Editor{
 bool captured=false;
public:
 void Initialise()override{}void SetHorizontalScrollPos()override{}bool ModifyScrollBars(Sci::Line,Sci::Line)override{return false;}
 void Copy()override{}void Paste()override{}void ClaimSelection()override{}void NotifyChange()override{}void NotifyParent(NotificationData)override{}
 void CopyToClipboard(const SelectionText&)override{}void SetMouseCapture(bool value)override{captured=value;}bool HaveMouseCapture()override{return captured;}
 std::string UTF8FromEncoded(std::string_view value)const override{return std::string(value);}std::string EncodedFromUTF8(std::string_view value)const override{return std::string(value);}
 sptr_t DefWndProc(Message,uptr_t,sptr_t)override{return 0;}
 void Original(){pdoc->RemoveWatcher(this,nullptr);
#include "notex_reference_editor_defaults_body.inc"
 }
 void Port(){pdoc->RemoveWatcher(this,nullptr);
#include "notex_editor_defaults_body.inc"
 }
 std::vector<int64_t>Snapshot()const{return {
#include "notex_editor_defaults_fields.inc"
 };}
};
#endif
namespace OriginalClock{
using TickerID=void*;using IdlerID=void*;
struct Timer{bool ticking;int ticksToWait;TickerID tickerID;Timer()noexcept;};struct Idler{bool state;IdlerID idlerID;Idler()noexcept;};
#include "notex_reference_editor_clock.inc"
}
namespace PortClock{
using TickerID=void*;using IdlerID=void*;
struct Timer{bool ticking;int ticksToWait;TickerID tickerID;Timer()noexcept;};struct Idler{bool state;IdlerID idlerID;Idler()noexcept;};
#include "notex_editor_clock.inc"
}
namespace OriginalSlop{
#include "notex_reference_CaretPolicySlop.inc"
#include "notex_reference_VisiblePolicySlop.inc"
#include "notex_reference_editor_key_fields.inc"
}
namespace PortSlop{
#include "notex_CaretPolicySlop.inc"
#include "notex_VisiblePolicySlop.inc"
#include "notex_editor_key_fields.inc"
static_assert(static_cast<int>(KeysFromWParam(0x12345678))==0x5678);
static_assert(static_cast<int>(KeyModFromWParam(0x12345678))==0x1234);
}
bool ScalarCompare(){size_t checked=0;
 OriginalClock::Timer originalTimer;PortClock::Timer portTimer;OriginalClock::Idler originalIdler;PortClock::Idler portIdler;
 if(std::tie(originalTimer.ticking,originalTimer.ticksToWait,originalTimer.tickerID)!=std::tie(portTimer.ticking,portTimer.ticksToWait,portTimer.tickerID)||std::tie(originalIdler.state,originalIdler.idlerID)!=std::tie(portIdler.state,portIdler.idlerID))return false;
 for(uintptr_t policy:{uintptr_t(0),uintptr_t(1),uintptr_t(8),uintptr_t(9),uintptr_t(0x7fffffff),uintptr_t(0x80000000),uintptr_t(0x12345678ffffffffull),~uintptr_t(0)})for(intptr_t slop:{intptr_t(0),intptr_t(1),intptr_t(-1),intptr_t(0x7fffffff),intptr_t(0x80000000),intptr_t(0x12345678ffffffffull),~intptr_t(0)}){
  OriginalSlop::CaretPolicySlop a(policy,slop);PortSlop::CaretPolicySlop b(policy,slop);OriginalSlop::VisiblePolicySlop c(policy,slop);PortSlop::VisiblePolicySlop d(policy,slop);++checked;
  if(a.policy!=b.policy||a.slop!=b.slop||c.policy!=d.policy||c.slop!=d.slop)return false;
  OriginalSlop::CaretPolicySlop e(static_cast<CaretPolicy>(policy),slop);PortSlop::CaretPolicySlop f(static_cast<CaretPolicy>(policy),slop);if(e.policy!=f.policy||e.slop!=f.slop)return false;
 }
 uintptr_t random=0x73912476abcdef13ull;for(size_t index=0;index<131072;++index){random=random*6364136223846793005ull+1442695040888963407ull;const auto a=OriginalSlop::KeysFromWParam(random),b=PortSlop::KeysFromWParam(random);const auto c=OriginalSlop::KeyModFromWParam(random),d=PortSlop::KeyModFromWParam(random);++checked;if(a!=b||c!=d){std::fprintf(stderr,"Editor packed key mismatch %zu\n",index);return false;}}
 std::printf("PASS Editor scalar defaults/slop/packed keys %zu original cases plus constexpr probes\n",checked);return true;
}
bool Compare(){if(!ScalarCompare())return false;
#if !defined(NOTEX_EDITOR_DEFAULTS_SCALAR_ONLY)
 DefaultsEditor original,port;original.Original();port.Port();if(original.Snapshot()!=port.Snapshot()){std::fprintf(stderr,"Editor default field mismatch\n");return false;}
 std::puts("PASS actual Editor original constructor body versus Rust default table: 67 typed state fields and watcher/representation reinitialization");
#endif
 return true;
}
}
extern "C" bool notex_compare_editor_defaults_reference(){try{return NativeEditorDefaultsReference::Compare();}catch(const std::exception&error){std::fprintf(stderr,"Editor defaults fixture error: %s\n",error.what());return false;}}

#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <limits>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
#include "ScintillaTypes.h"
#include "ScintillaMessages.h"
#include "Position.h"
#include "Debugging.h"
#include "Selection.h"
#include "notex_editor_selection_messages_ffi.h"
namespace NotexEditorSelectionMessagesReference{
using namespace Scintilla;using namespace Scintilla::Internal;
#include "notex_reference_editor_selection_messages_map.inc"
struct Model{Selection sel;size_t activeIndex=0;int seed=0,throwAt=-1;std::vector<std::tuple<int,Sci::Position,Sci::Position>>events;
void Hit(int op,Sci::Position a=0,Sci::Position b=0){events.emplace_back(op,a,b);if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected indexed selection failure");}
void InvalidateRange(Sci::Position a,Sci::Position b){Hit(3,a,b);if(seed%4==0){auto&r=sel.Range(activeIndex);r.caret.Add(-1);r.anchor.Add(2);}}
void ContainerNeedsUpdate(Update){Hit(4);if(seed%7==0)sel.SetMoveExtends(false);}
void SetSelection(SelectionPosition caret,SelectionPosition anchor){Hit(16,caret.Position(),anchor.Position());sel.SetSelection(SelectionRange(caret,anchor));}
void InvalidateWholeSelection(){Hit(17);}
};
struct OriginalEditor:Model{void SetSelectionNMessage(Message,uptr_t,sptr_t);void SetSelectionMode(uptr_t,bool);};
struct OwnedEditor:Model{void SetSelectionNMessage(Message,uptr_t,sptr_t);void SetSelectionMode(uptr_t,bool);};
#define Editor OriginalEditor
#include "notex_reference_editor_selection_messages_indexed.inc"
#include "notex_reference_editor_selection_messages_mode.inc"
#undef Editor
#define Editor OwnedEditor
void Editor::SetSelectionNMessage(Message iMessage,uptr_t wParam,sptr_t lParam){
#include "notex_editor_selection_messages_indexed_body.inc"
}
void Editor::SetSelectionMode(uptr_t wParam,bool setMoveExtends){
#include "notex_editor_selection_messages_mode_body.inc"
}
#undef Editor
bool Compare(){size_t cases=0;for(int seed=0;seed<320;++seed)for(int kind=0;kind<9;++kind)for(int indexKind=0;indexKind<3;++indexKind)for(int fail=-1;fail<9;++fail){OriginalEditor a;OwnedEditor b;for(Model*m:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){m->seed=seed;m->throwAt=fail;m->sel.SetSelection(SelectionRange(SelectionPosition(seed%50,seed%4),SelectionPosition((seed*3)%50,(seed/2)%4)));for(int r=0;r<seed%4;++r)m->sel.AddSelectionWithoutTrim(SelectionRange(SelectionPosition((seed+r*5)%50,seed%3),SelectionPosition((seed+r*7)%50,(seed/2)%4)));m->sel.Rectangular()=m->sel.RangeMain();m->sel.selType=static_cast<Selection::SelTypes>(seed%5);m->sel.SetMoveExtends(seed%2==0);m->sel.SetMain(seed%m->sel.Count());m->activeIndex=indexKind==0?0:m->sel.Count()-1;}
constexpr Message messages[]={Message::SetSelectionNCaret,Message::SetSelectionNAnchor,Message::SetSelectionNCaretVirtualSpace,Message::SetSelectionNAnchorVirtualSpace,Message::SetSelectionNStart,Message::SetSelectionNEnd,static_cast<Message>(123)};const uptr_t index=indexKind==2?std::numeric_limits<uptr_t>::max():a.activeIndex;const sptr_t values[]={-5,0,seed%70,(sptr_t{1}<<33)+2,std::numeric_limits<sptr_t>::min()+1};const uptr_t modes[]={0,1,2,3,4,std::numeric_limits<uptr_t>::max(),(uptr_t{1}<<32)+1};auto run=[&](auto&e){if(kind<7)e.SetSelectionNMessage(messages[kind],index,values[seed%5]);else e.SetSelectionMode(modes[seed%7],kind==8);};bool fa=false,fb=false;try{run(a);}catch(...){fa=true;}try{run(b);}catch(...){fb=true;}
if(fa!=fb||a.events!=b.events||a.sel.ToString()!=b.sel.ToString()||a.sel.MoveExtends()!=b.sel.MoveExtends()){std::fprintf(stderr,"editor selection messages mismatch seed=%d kind=%d index=%d throw=%d failures=%d/%d selection=%s/%s events=%zu/%zu\n",seed,kind,indexKind,fail,fa,fb,a.sel.ToString().c_str(),b.sel.ToString().c_str(),a.events.size(),b.events.size());for(const auto&[op,x,y]:a.events)std::fprintf(stderr," A %d %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y));for(const auto&[op,x,y]:b.events)std::fprintf(stderr," B %d %lld %lld\n",op,static_cast<long long>(x),static_cast<long long>(y));return false;}++cases;}
std::printf("PASS editor selection messages: %zu indexed-setter/mode/invalid-index/virtual-space/large-value/reentry/throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_selection_messages_reference(){return NotexEditorSelectionMessagesReference::Compare();}

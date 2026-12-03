#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
namespace EditorRemainingFixture{
using namespace Scintilla;
struct Event{int op;ptrdiff_t a,b;bool operator==(const Event&o)const{return op==o.op&&a==o.a&&b==o.b;}};
struct Trace{std::vector<Event>events;int fail=-1;void Hit(int op,ptrdiff_t a=0,ptrdiff_t b=0){events.push_back({op,a,b});if(static_cast<int>(events.size())==fail)throw std::runtime_error("remaining state failure");}};
struct Document{Trace*trace;struct Decorations{Trace*trace;void DeleteLexerDecorations(){trace->Hit(0);}}owned;Decorations*decorations=&owned;explicit Document(Trace&trace):trace(&trace),owned{&trace}{}void StartStyling(Sci::Position position){trace->Hit(1,position);}Sci::Position Length(){trace->Hit(2);return 120;}void SetStyleFor(Sci::Position length,int style){trace->Hit(3,length,style);}Sci::Line LinesTotal(){trace->Hit(4);return 12;}void ClearLevels(){trace->Hit(5);}};
struct Contraction{Trace*trace;void ShowAll(){trace->Hit(6);}};struct Selection{Trace*trace;void DropSelection(size_t index){trace->Hit(7,index);}};
struct Base{Trace trace;Document document{trace};Document*pdoc=&document;Contraction contraction{&trace};Contraction*pcs=&contraction;Selection sel{&trace};void SetAnnotationHeights(Sci::Line start,Sci::Line end){trace.Hit(8,start,end);}void ContainerNeedsUpdate(Update update){trace.Hit(9,static_cast<int>(update));}void Redraw(){trace.Hit(10);}};
}
namespace PortRemainingState{
using namespace EditorRemainingFixture;
struct Editor:Base{void ClearDocumentStyle();void DropSelection(size_t part);};
#include "notex_editor_remaining_state_ffi.h"
#include "notex_editor_remaining_state_methods.inc"
}
namespace OriginalRemainingState{
using namespace EditorRemainingFixture;
struct Editor:Base{void ClearDocumentStyle();void DropSelection(size_t part);};
#include "notex_reference_editor_remaining_state.inc"
}
extern "C" bool notex_compare_editor_remaining_state_reference(){for(int kind=0;kind<2;++kind)for(int fail=-1;fail<12;++fail){PortRemainingState::Editor a;OriginalRemainingState::Editor b;a.trace.fail=b.trace.fail=fail;bool at=false,bt=false;try{if(kind)a.DropSelection(3);else a.ClearDocumentStyle();}catch(const std::runtime_error&){at=true;}try{if(kind)b.DropSelection(3);else b.ClearDocumentStyle();}catch(const std::runtime_error&){bt=true;}if(at!=bt||a.trace.events!=b.trace.events)return false;}std::puts("PASS original Editor clear document styles and drop selection order and native failures");return true;}

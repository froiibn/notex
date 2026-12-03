#include <cstdint>
#include <cstdio>
#include <cstring>
#include <memory>
#include <map>
#include <stdexcept>
#include <tuple>
#include <vector>
#include "ScintillaTypes.h"
#include "Position.h"
#include "Geometry.h"
namespace Scintilla::Internal{class Surface;class Font;}
#include "XPM.h"
#define LineMarker NotexDefaultOriginalMarker
#include "../../scintilla/src/LineMarker.h"
#undef LineMarker
#undef LINEMARKER_H
#define LineMarker NotexDefaultPortMarker
#include "LineMarker.h"
#undef LineMarker
extern "C" void notex_engine_default_values(unsigned,int64_t*)noexcept;
extern "C" unsigned notex_engine_line_vector_kind(bool)noexcept;
namespace Scintilla::Internal {
#define LineMarker NotexDefaultPortMarker
#include "notex_engine_marker_default.inc"
#undef LineMarker
}
namespace NotexEngineDefaultsReference{
using namespace Scintilla;
struct Environment{int fail=-1,calls=0;std::vector<int>trace;};thread_local Environment*current=nullptr;
void Hit(int op){current->trace.push_back(op);if(current->calls++==current->fail)throw std::runtime_error("constructor boundary fault");}
struct UndoHistory{UndoHistory(){Hit(1);}~UndoHistory(){current->trace.push_back(11);}};
struct ILineVector{virtual~ILineVector(){current->trace.push_back(12);}virtual int Width()const=0;};
template<class T>struct LineVector:ILineVector{LineVector(){Hit(sizeof(T)==4?2:3);}int Width()const override{return sizeof(T);}};
struct SpecialRepresentations{SpecialRepresentations(){Hit(4);}~SpecialRepresentations(){current->trace.push_back(14);}};
struct Document{explicit Document(DocumentOption option){Hit(5);Hit(100+static_cast<int>(option));}void AddRef(){Hit(6);}bool IsLarge()const{return false;}};
struct Contraction{~Contraction(){current->trace.push_back(15);}};std::unique_ptr<Contraction>ContractionStateCreate(bool large){Hit(large?8:7);return std::make_unique<Contraction>();}
struct SelectionPosition{Sci::Position value;explicit SelectionPosition(Sci::Position p=0):value(p){}};
constexpr int StyleBraceBad=35;struct LineLayout{static constexpr int wrapWidthInfinite=0x7ffffff;};
#define NOTEX_CELL_DEFAULT_CLASS class CellBuffer{public:bool hasStyles,largeDocument,readOnly=true,utf8Substance=true;LineEndType utf8LineEnds=LineEndType::Unicode;bool collectingUndo=false;std::unique_ptr<UndoHistory>uh;std::unique_ptr<ILineVector>plv;CellBuffer(bool,bool);};
#define NOTEX_MODEL_DEFAULT_CLASS class EditModel{public:bool inOverstrike=true;int xOffset=123;bool trackLineWidth=true;SelectionPosition posDrag;Sci::Position braces[2];int bracesMatchStyle=0,highlightGuideColumn=12;bool hasFocus=true,primarySelection=false;IMEInteraction imeInteraction=IMEInteraction::Inline;Bidirectional bidirectional=Bidirectional::R2L;FoldFlag foldFlags=static_cast<FoldFlag>(1);FoldDisplayTextStyle foldDisplayTextStyle=FoldDisplayTextStyle::Standard;bool hotspotSingleLine=false;Sci::Position hoverIndicatorPos=12;int wrapWidth=17;std::unique_ptr<SpecialRepresentations>reprs;Document*pdoc=nullptr;std::unique_ptr<Contraction>pcs;EditModel();};
namespace Original{NOTEX_CELL_DEFAULT_CLASS NOTEX_MODEL_DEFAULT_CLASS
#include "notex_reference_engine_defaults_0.inc"
#include "notex_reference_engine_defaults_1.inc"
}
namespace Port{NOTEX_CELL_DEFAULT_CLASS NOTEX_MODEL_DEFAULT_CLASS
#include "notex_engine_defaults_0.inc"
#include "notex_engine_defaults_1.inc"
}
template<class C>std::vector<int64_t>Cell(bool style,bool large){C c(style,large);return {c.hasStyles,c.largeDocument,c.readOnly,c.utf8Substance,int(c.utf8LineEnds),c.collectingUndo,c.uh!=nullptr,c.plv->Width()};}
template<class M>std::vector<int64_t>Model(){M m;const std::vector<int64_t>v{m.inOverstrike,m.xOffset,m.trackLineWidth,m.posDrag.value,m.braces[0],m.braces[1],m.bracesMatchStyle,m.highlightGuideColumn,m.hasFocus,m.primarySelection,int(m.imeInteraction),int(m.bidirectional),int(m.foldFlags),int(m.foldDisplayTextStyle),m.hotspotSingleLine,m.hoverIndicatorPos,m.wrapWidth,m.reprs!=nullptr,m.pdoc!=nullptr,m.pcs!=nullptr};delete m.pdoc;return v;}
template<class Marker>std::vector<int64_t>MarkerDefaults(){Marker m;return {int(m.markType),uint32_t(m.fore.AsInteger()),uint32_t(m.back.AsInteger()),uint32_t(m.backSelected.AsInteger()),int(m.layer),int(m.alpha),int64_t(m.strokeWidth),m.customDraw!=nullptr,m.pxpm!=nullptr,m.image!=nullptr};}
bool Compare(){size_t count=0;for(bool styles:{false,true})for(bool large:{false,true})for(int fail:{-1,0,1,2,3}){Environment a,b;a.fail=b.fail=fail;std::vector<int64_t>x,y;bool ax=false,bx=false;current=&a;try{x=Cell<Original::CellBuffer>(styles,large);}catch(...){ax=true;}current=&b;try{y=Cell<Port::CellBuffer>(styles,large);}catch(...){bx=true;}++count;if(x!=y||ax!=bx||a.trace!=b.trace)return false;}
 for(int fail:{-1,0,1,2,3,4,5,6,7}){Environment a,b;a.fail=b.fail=fail;std::vector<int64_t>x,y;bool ax=false,bx=false;current=&a;try{x=Model<Original::EditModel>();}catch(...){ax=true;}current=&b;try{y=Model<Port::EditModel>();}catch(...){bx=true;}++count;if(x!=y||ax!=bx||a.trace!=b.trace){std::fprintf(stderr,"Model defaults failure %d traces %zu/%zu\n",fail,a.trace.size(),b.trace.size());return false;}}
 const auto a=MarkerDefaults<Scintilla::Internal::NotexDefaultOriginalMarker>(),b=MarkerDefaults<Scintilla::Internal::NotexDefaultPortMarker>();if(a!=b)return false;
 std::printf("PASS engine defaults %zu native constructor option/failure/destruction traces and actual marker header defaults\n",count+1);return true;}
}
extern "C" bool notex_compare_engine_defaults_reference(){return NotexEngineDefaultsReference::Compare();}

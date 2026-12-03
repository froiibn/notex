using Scintilla::PrintOption;using Scintilla::Wrap;using Scintilla::PhasesDraw;using Scintilla::LineCache;
struct Event {int operation;size_t value;bool operator==(const Event &other)const{return operation==other.operation&&value==other.value;}};
inline std::vector<Event> events;inline int fail=0;
constexpr size_t positionCacheDefaultSize=0x400;
struct PrintParameters {int magnification=-90;PrintOption colourMode=PrintOption::BlackOnWhite;Wrap wrapState=Wrap::None;PrintParameters()noexcept;};
struct Cache {void SetLevel(LineCache level){events.push_back({0,static_cast<size_t>(level)});}};
struct PositionCache {~PositionCache(){events.push_back({3,0});}void SetSize(size_t size){events.push_back({2,size});if(fail==2)throw std::runtime_error("size");}};
inline std::unique_ptr<PositionCache>CreatePositionCache(){events.push_back({1,0});if(fail==1)throw std::runtime_error("create");return std::make_unique<PositionCache>();}
struct EditView {
 int tabWidthMinimumPixels=-90;bool drawOverstrikeCaret=false,bufferedDraw=false;PhasesDraw phasesDraw=PhasesDraw::Multiple;int lineWidthMaxSeen=-90;
 bool additionalCaretsBlink=false,additionalCaretsVisible=false,imeCaretBlockOverride=true;Cache llc;std::unique_ptr<PositionCache>posCache;
 unsigned maxLayoutThreads=99;int tabArrowHeight=99;void(*customDrawTabArrow)()=nullptr;void(*customDrawWrapMarker)()=nullptr;
 EditView();
};

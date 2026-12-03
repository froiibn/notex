using namespace Scintilla;using namespace Scintilla::Internal;
struct Editor;
struct Event{int op;ptrdiff_t value;};
struct Trace{std::vector<Event>events;int fail=-1,mutateAt=0;void(*mutate)(Editor*)=nullptr;Editor*owner=nullptr;void Hit(int op,ptrdiff_t value=0){events.push_back({op,value});if(mutate&&static_cast<int>(events.size())>mutateAt)mutate(owner);if(static_cast<int>(events.size())==fail)throw std::runtime_error("visibility failure");}};
struct SelectionPosition{Sci::Position position,space;explicit SelectionPosition(Sci::Position p=0,Sci::Position s=0):position(p),space(s){}Sci::Position Position()const{return position;}bool operator==(const SelectionPosition&other)const{return position==other.position&&space==other.space;}};
struct SelectionRange{SelectionPosition caret,anchor;};
enum class XYScrollOptions{none=0,useMargin=1,vertical=2,horizontal=4,all=7};
struct CaretPolicySlop{CaretPolicy policy;int slop;};struct CaretPolicies{CaretPolicySlop x,y;};
struct ViewStyle{Trace*trace=nullptr;int lineHeight=13;double aveCharWidth=7.25;bool block=false;bool IsBlockCaretStyle()const{trace->Hit(0,block);return block;}};
struct Editor{
 using PolicyType=CaretPolicies;using OptionsType=XYScrollOptions;
 Trace trace;ViewStyle vs;struct View{bool imeCaretBlockOverride=false;}view;
 PRectangle client{20.5,1.25,180.75,100.5};Point origin{2.25,-3.5};int xOffset=7;Sci::Line topLine=3;Sci::Line screen=7;bool wrapping=false;SelectionRange range;
 Editor(){trace.owner=this;vs.trace=&trace;}
 PRectangle GetTextRectangle(){trace.Hit(1);return client;}Point GetVisibleOriginInMain(){trace.Hit(2);return origin;}
 Point LocationFromPosition(SelectionPosition p){trace.Hit(3,p.Position());return Point(p.Position()*1.75-xOffset,p.Position()*1.25+p.space);}
 Sci::Line DisplayFromPosition(Sci::Position position){trace.Hit(4,position);return position/8;}
 Sci::Line LinesOnScreen(){trace.Hit(5);return screen;}Sci::Line MaxScrollPos(){trace.Hit(6);return 80;}bool Wrapping(){trace.Hit(7);return wrapping;}
 struct XYScrollPosition{int xOffset;Sci::Line topLine;XYScrollPosition(int x,Sci::Line top):xOffset(x),topLine(top){}};
 XYScrollPosition XYScrollToMakeVisible(const SelectionRange&range,const XYScrollOptions options,CaretPolicies policies);
};

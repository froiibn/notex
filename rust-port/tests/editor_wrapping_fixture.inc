using namespace Scintilla;using namespace Scintilla::Internal;
struct Editor;
struct Event{int op;ptrdiff_t a,b;double real;bool operator==(const Event&o)const{return op==o.op&&a==o.a&&b==o.b&&real==o.real;}};
struct Trace{
 std::mutex mutex;std::vector<Event>events;int fail=-1,mutateAt=0;void(*mutate)(Editor*)=nullptr;Editor*owner=nullptr;
 void Hit(int op,ptrdiff_t a=0,ptrdiff_t b=0,double real=0,bool throws=true){std::lock_guard<std::mutex>guard(mutex);events.push_back({op,a,b,real});if(mutate&&static_cast<int>(events.size())>mutateAt)mutate(owner);if(throws&&static_cast<int>(events.size())==fail)throw std::runtime_error("wrap failure");}
};
inline Trace*activeTrace=nullptr;
struct LineLayout{
 static constexpr int wrapWidthInfinite=0x7ffffff;enum class ValidLevel{invalid,positions};Sci::Line lineNumber;int lines=1;int capacity;Trace*trace;
 LineLayout(Sci::Line line,int capacity):lineNumber(line),capacity(capacity),trace(activeTrace){trace->Hit(1,line,capacity);}
 ~LineLayout(){trace->Hit(2,lineNumber,std::uncaught_exceptions(),capacity,false);}
 void ReSet(Sci::Line line,Sci::Position length){lineNumber=line;trace->Hit(3,line,length);}
};
struct SignificantLines{
 Sci::Line lineCaret,lineTop,linesOnScreen;LineCache level;
 bool LineMayCache(Sci::Line line)const noexcept{switch(level){case LineCache::None:return false;case LineCache::Caret:return line==lineCaret;case LineCache::Page:return std::abs(line-lineCaret)<linesOnScreen||((line>=lineTop)&&(line<=lineTop+linesOnScreen));default:return true;}}
};
struct WrapPending{enum{lineLarge=0x7ffffff};Sci::Line start=lineLarge,end=lineLarge;void Reset()noexcept{start=end=lineLarge;}void Wrapped(Sci::Line line)noexcept{if(start==line)++start;}bool NeedsWrap()const noexcept{return start<end;}bool AddRange(Sci::Line first,Sci::Line last)noexcept{const bool needed=NeedsWrap();bool changed=false;if(start>first){start=first;changed=true;}if(end<last||!needed){end=last;changed=true;}return changed;}};
struct Surface{Trace*trace;bool safe=true;bool SupportsFeature(Supports feature)const{trace->Hit(4,static_cast<int>(feature));return safe;}};
struct ElapsedPeriod{Trace*trace=activeTrace;int samples=0;ElapsedPeriod(){trace->Hit(5);}double Duration(bool reset=false){trace->Hit(6,reset);return(++samples)*0.125;}};
struct Document{
 Trace*trace=nullptr;Sci::Line total=12;std::array<int,6>lengths{4,40,3999,4000,4001,9000};
 Sci::Position LineLength(Sci::Line line)const{trace->Hit(7,line);return lengths[static_cast<size_t>(line)%lengths.size()];}
 Sci::Position LineStart(Sci::Line line)const{trace->Hit(8,line);return line*10000;}
 Sci::Line SciLineFromPosition(Sci::Position position)const{trace->Hit(9,position);return position/10000;}
 Sci::Line AnnotationLines(Sci::Line line)const{trace->Hit(10,line);return line%3;}
 Sci::Line LinesTotal()const{trace->Hit(11,total);return total;}
 Sci::Line LineFromPositionAfter(Sci::Line start,size_t bytes)const{trace->Hit(12,start,bytes);return std::min<Sci::Line>(total,start+static_cast<Sci::Line>(bytes/1000)+1);}
 void EnsureStyledTo(Sci::Position position){trace->Hit(13,position);}
};
struct Contraction{
 Trace*trace=nullptr;std::array<int,32>heights{};Sci::Line lines=12;
 bool SetHeight(Sci::Line line,int height){trace->Hit(14,line,height);int&old=heights[static_cast<size_t>(line)%heights.size()];const bool changed=old!=height;old=height;return changed;}
 Sci::Line DocFromDisplay(Sci::Line line)const{trace->Hit(15,line);return line/2;}
 Sci::Line DisplayFromDoc(Sci::Line line)const{trace->Hit(16,line);return line*2;}
 Sci::Line DisplayFromDocSub(Sci::Line line,Sci::Line sub)const{trace->Hit(17,line,sub);return line*2+sub;}
 Sci::Line LinesInDoc()const{trace->Hit(18,lines);return lines;}
 bool GetVisible(Sci::Line line)const{trace->Hit(19,line);return line%3!=1;}
};
struct ViewStyle{struct WrapStyle{Wrap state=Wrap::Word;}wrap;AnnotationVisible annotationVisible=AnnotationVisible::Hidden;int textStart=25,rightMarginWidth=6;};
struct View{
 struct Cache{Trace*trace=nullptr;LineCache level=LineCache::Caret;LineCache GetLevel()const{trace->Hit(20,static_cast<int>(level));return level;}void Invalidate(LineLayout::ValidLevel validity){trace->Hit(21,static_cast<int>(validity));}}llc;
 Trace*trace=nullptr;unsigned maxLayoutThreads=1;bool nullLayout=false;
 std::shared_ptr<LineLayout>RetrieveLineLayout(Sci::Line line,Editor&){trace->Hit(22,line);if(nullLayout)return{};return std::make_shared<LineLayout>(line,250);}
 void LayoutLine(Editor&,Surface*,const ViewStyle&,LineLayout*line,int width,bool multi=false){trace->Hit(23,line->lineNumber,multi,width);line->lines=1+static_cast<int>(line->lineNumber%4);}
};
struct AutoSurface{Editor*editor;Surface surface;bool created;explicit AutoSurface(const Editor*);~AutoSurface();operator Surface*()const;};
struct Editor{
 enum class WrapScope{wsAll,wsVisible,wsIdle};struct LineDocSub{Sci::Line lineDoc=0,subLine=0;};
 Trace trace;Document document;Document*pdoc=&document;Contraction contraction;Contraction*pcs=&contraction;ViewStyle vs;View view;
 struct Selection{Trace*trace=nullptr;Sci::Position caret=20000;Sci::Position MainCaret()const{trace->Hit(24,caret);return caret;}}sel;
 struct Duration{Trace*trace=nullptr;size_t actions=10000;double sampled=0;size_t bytes=0;size_t ActionsInAllowedTime(double seconds){trace->Hit(25,actions,0,seconds);return actions;}void AddSample(size_t count,double duration){trace->Hit(26,count,0,duration);bytes=count;sampled=duration;}}durationWrapOneByte;
 Sci::Line topLine=3;int wrapWidth=100;WrapPending wrapPending;std::optional<LineDocSub>scrollToAfterWrap;bool insideWrapScroll=false,idleAvailable=true,surfaceAvailable=true;
 Editor(){trace.owner=this;activeTrace=&trace;document.trace=contraction.trace=view.trace=view.llc.trace=sel.trace=durationWrapOneByte.trace=&trace;}
 Sci::Line LinesOnScreen()const{const_cast<Trace&>(trace).Hit(27);return 5;}
 bool SetIdle(bool state){trace.Hit(28,state);return idleAvailable;}
 PRectangle GetClientRectangle()const{const_cast<Trace&>(trace).Hit(29);return PRectangle(0,0,240,170);}
 void RefreshStyleData(){trace.Hit(30);}void SetScrollBars(){trace.Hit(31,insideWrapScroll);}
 Sci::Line MaxScrollPos()const{const_cast<Trace&>(trace).Hit(32);return 21;}void SetTopLine(Sci::Line top){trace.Hit(33,top,insideWrapScroll);topLine=top;}void SetVerticalScrollPos(){trace.Hit(34,insideWrapScroll);}
 bool Wrapping()const noexcept;void NeedWrapping(Sci::Line docLineStart=0,Sci::Line docLineEnd=WrapPending::lineLarge);bool WrapOneLine(Surface*surface,Sci::Line lineToWrap);
 bool WrapBlock(Surface*surface,Sci::Line lineToWrap,Sci::Line lineToWrapEnd);bool WrapLines(WrapScope ws);
};
AutoSurface::AutoSurface(const Editor*owner):editor(const_cast<Editor*>(owner)),surface{&editor->trace},created(editor->surfaceAvailable){editor->trace.Hit(35,created);}
AutoSurface::~AutoSurface(){editor->trace.Hit(36,std::uncaught_exceptions(),0,0,false);}
AutoSurface::operator Surface*()const{return created?const_cast<Surface*>(&surface):nullptr;}
constexpr Sci::Position lengthToMultiThread=4000;constexpr int lengthCommon=200;
template<typename Func>void RunThreads(size_t threads,Func fun){if(threads<=1)fun();else{std::vector<std::future<void>>futures(threads);for(size_t thread=0;thread<threads;++thread)futures[thread]=std::async(std::launch::async,fun);for(auto&future:futures)future.get();}}


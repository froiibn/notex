using namespace Scintilla;using namespace Scintilla::Internal;
constexpr int StyleDefault=static_cast<int>(StylesCommon::Default);
struct Editor;
struct Event{int op,id;ptrdiff_t a,b;PRectangle rect;double real;};
struct Trace{
 std::vector<Event>events;int fail=-1,mutateAt=0;void(*mutate)(Editor*)=nullptr;Editor*owner=nullptr;
 void Hit(int op,int id=0,ptrdiff_t a=0,ptrdiff_t b=0,PRectangle rect=PRectangle{},double real=0,bool throws=true){events.push_back({op,id,a,b,rect,real});if(mutate&&static_cast<int>(events.size())>mutateAt)mutate(owner);if(throws&&static_cast<int>(events.size())==fail)throw std::runtime_error("paint failure");}
};
struct Surface{
 Trace*trace;int id;bool initialised=true;int allocated=0;double width=12.5;
 Surface(Trace*trace,int id):trace(trace),id(id){}~Surface(){trace->Hit(0,id,std::uncaught_exceptions(),0,PRectangle{},0,false);}
 bool Initialised(){trace->Hit(1,id);return initialised;}
 void SetMode(int mode){trace->Hit(2,id,mode);}
 void FlushDrawing(){trace->Hit(3,id);}
 void Copy(PRectangle rect,Point point,Surface&from){trace->Hit(4,id,from.id,0,rect,point.x+point.y);}
 std::unique_ptr<Surface>AllocatePixMap(int w,int h){trace->Hit(5,id,w,h);return std::make_unique<Surface>(trace,100+ ++allocated);}
 void SetClip(PRectangle rect){trace->Hit(6,id,0,0,rect);}void PopClip(){trace->Hit(7,id);}
 void FillRectangle(PRectangle rect,ColourRGBA colour){trace->Hit(8,id,colour.AsInteger(),0,rect);}
 double WidthText(const int*font,std::string_view text){trace->Hit(9,id,font?*font:-1,text.size(),PRectangle{},width);return width;}
};
struct ViewStyle{
 struct Style{std::shared_ptr<int>font=std::make_shared<int>(1);ColourRGBA back{static_cast<int>(0xff102030)};};std::array<Style,64>styles;
 int fixedColumnWidth=22,lineHeight=13,rightMarginWidth=6,leftMarginWidth=4,textStart=25;bool marginInside=true;
};
struct View{
 Trace*trace=nullptr;bool bufferedDraw=true;int lineWidthMaxSeen=120;std::unique_ptr<Surface>pixmapLine;
 void RefreshPixMaps(Surface*surface,const ViewStyle&){trace->Hit(10,surface->id);}
 void PaintText(Surface*surface,Editor&,const ViewStyle&,PRectangle area,PRectangle client){trace->Hit(11,surface->id,0,0,area,client.right);}
 Sci::Position FormatRange(bool draw,CharacterRangeFull range,Rectangle rect,Surface*surface,Surface*measure,Editor&,const ViewStyle&){trace->Hit(12,surface->id,range.cpMin,range.cpMax,PRectangle(rect.left,rect.top,rect.right,rect.bottom),draw?measure->id:-measure->id);return range.cpMax-1;}
};
struct MarginView{
 Trace*trace=nullptr;std::unique_ptr<Surface>pixmapSelMargin,pixmapSelPattern;
 void RefreshPixMaps(Surface*surface,const ViewStyle&){trace->Hit(13,surface->id);}
 void PaintMargin(Surface*surface,Sci::Line top,PRectangle area,PRectangle margin,Editor&,const ViewStyle&){trace->Hit(14,surface->id,top,static_cast<ptrdiff_t>(area.bottom),margin);}
};
struct Contraction{Trace*trace=nullptr;Sci::Line DocFromDisplay(Sci::Line line)const{trace->Hit(15,0,line);return line/2;}};
struct AutoSurface{
 Editor*editor;std::unique_ptr<Surface>surface;
 explicit AutoSurface(const Editor*);AutoSurface(SurfaceID,const Editor*,Technology);
 ~AutoSurface();operator Surface*()const{return surface.get();}Surface*operator->()const{return surface.get();}
};
struct Editor{
 enum class PaintState{notPainting,painting,abandoned};enum class WrapScope{wsAll,wsVisible,wsIdle};enum class TickReason{caret,scroll,widen,dwell,platform};
 static constexpr int tickerIntervalWiden=50,tickerToleranceFraction=10;
 Trace trace;Surface main{&trace,1};ViewStyle vs;View view;MarginView marginView;Contraction contraction;Contraction*pcs=&contraction;
 PRectangle client{0.5,1.25,240.75,170.5};PRectangle*externalArea=nullptr;RangeToFormat*legacyFormat=nullptr;RangeToFormatFull*fullFormat=nullptr;
 PaintState paintState=PaintState::painting;bool redrawPendingText=true,redrawPendingMargin=true,paintAbandonedByStyling=false;
 bool horizontalScrollBarVisible=true,trackLineWidth=true,insideWrapScroll=false,wrapping=true,notifyUpdate=false,wrapChanged=false,paintingAllText=false,fineRunning=false,modified=false;
 bool drawingAvailable=true,measureAvailable=true;int scrollWidth=100,wrapWidth=100;Sci::Line topLine=3,maximum=21;std::optional<int>scrollToAfterWrap{3};double textWidth=12.5;
 Editor(){trace.owner=this;view.trace=marginView.trace=contraction.trace=&trace;view.pixmapLine=std::make_unique<Surface>(&trace,2);marginView.pixmapSelMargin=std::make_unique<Surface>(&trace,3);marginView.pixmapSelPattern=std::make_unique<Surface>(&trace,4);}
 void RefreshStyleData(){trace.Hit(16);}PRectangle GetClientRectangle()const{const_cast<Trace&>(trace).Hit(17,0,0,0,client);return client;}
 Point GetVisibleOriginInMain()const{const_cast<Trace&>(trace).Hit(18);return Point(2.5,3.25);}int CurrentSurfaceMode()const{const_cast<Trace&>(trace).Hit(19);return 27;}
 void StyleAreaBounded(PRectangle area,bool scrolling){trace.Hit(20,0,scrolling,0,area);}bool NotifyUpdateUI(){trace.Hit(21);return notifyUpdate;}
 bool WrapLines(WrapScope scope){trace.Hit(22,0,static_cast<int>(scope));return wrapChanged;}
 bool AbandonPaint(){trace.Hit(23);if(paintState==PaintState::painting&&!paintingAllText)paintState=PaintState::abandoned;return paintState==PaintState::abandoned;}
 bool Wrapping()const noexcept{return wrapping;}void NeedWrapping(Sci::Line line=0){trace.Hit(24,0,line);}
 bool FineTickerRunning(TickReason reason){trace.Hit(25,0,static_cast<int>(reason));return fineRunning;}void FineTickerStart(TickReason reason,int interval,int tolerance){trace.Hit(26,0,static_cast<int>(reason),interval,PRectangle{},tolerance);}
 void NotifyPainted(){trace.Hit(27);}Sci::Line MaxScrollPos()const{const_cast<Trace&>(trace).Hit(28,0,maximum);return maximum;}Sci::Line LinesOnScreen()const{const_cast<Trace&>(trace).Hit(29);return 5;}
 bool ModifyScrollBars(Sci::Line maximum,Sci::Line page){trace.Hit(30,0,maximum,page);return modified;}
 void DwellEnd(bool moved){trace.Hit(31,0,moved);}void SetTopLine(Sci::Line line){trace.Hit(32,0,line);topLine=line;}void Redraw(){trace.Hit(33);}void DropGraphics(){trace.Hit(34);}void SetScrollBars(){trace.Hit(35);}
 void PaintSelMargin(Surface*surfaceWindow,const PRectangle&rc);void RefreshPixMaps(Surface*surfaceWindow);void Paint(Surface*surfaceWindow,PRectangle rcArea);
 Sci::Position FormatRange(Message iMessage,uptr_t wParam,sptr_t lParam);long TextWidth(uptr_t style,const char*text);void SetVerticalScrollPos();void ChangeScrollBars();void ChangeSize();
};
AutoSurface::AutoSurface(const Editor*owner):editor(const_cast<Editor*>(owner)){editor->trace.Hit(36,0,0);if(editor->drawingAvailable){surface=std::make_unique<Surface>(&editor->trace,10);surface->width=editor->textWidth;}}
AutoSurface::AutoSurface(SurfaceID id,const Editor*owner,Technology technology):editor(const_cast<Editor*>(owner)){const auto n=reinterpret_cast<intptr_t>(id);editor->trace.Hit(36,static_cast<int>(n),static_cast<int>(technology));if((n==10?editor->drawingAvailable:editor->measureAvailable))surface=std::make_unique<Surface>(&editor->trace,static_cast<int>(n));}
AutoSurface::~AutoSurface(){editor->trace.Hit(37,0,surface?surface->id:-1,std::uncaught_exceptions(),PRectangle{},0,false);}
inline void*PtrFromSPtr(sptr_t value){return reinterpret_cast<void*>(value);}


using namespace Scintilla;
struct Editor;
struct Event{int op,id;ptrdiff_t value;};
struct Trace{std::vector<Event>events;int fail=-1,mutateAt=0;void(*mutate)(Editor*)=nullptr;Editor*owner=nullptr;void Hit(int op,int id=0,ptrdiff_t value=0,bool throws=true){events.push_back({op,id,value});if(mutate&&static_cast<int>(events.size())>mutateAt)mutate(owner);if(throws&&static_cast<int>(events.size())==fail)throw std::runtime_error("document swap failure");}};
inline Trace*activeTrace=nullptr;struct Document;inline std::vector<Document*>documents;inline int nextID=0;
struct Document{
 Trace*trace;int id,refs=0,watchers=0;bool large=false;Sci::Line total=7;
 explicit Document(DocumentOption option):trace(activeTrace),id(++nextID){trace->Hit(0,id,static_cast<int>(option));documents.push_back(this);}
 void RemoveWatcher(Editor*,void*){trace->Hit(1,id);--watchers;}void AddWatcher(Editor*,void*){trace->Hit(2,id);++watchers;}
 void Release(){trace->Hit(3,id);--refs;}void AddRef(){trace->Hit(4,id);++refs;}
 bool IsLarge(){trace->Hit(5,id);return large;}Sci::Line LinesTotal(){trace->Hit(6,id);return total;}
};
struct ModelState{Trace*trace;~ModelState(){trace->Hit(7,0,std::uncaught_exceptions(),false);}};
struct Contraction{Trace*trace;bool large;void Clear(){trace->Hit(8);}void InsertLines(Sci::Line first,Sci::Line count){trace->Hit(9,static_cast<int>(first),count);}~Contraction(){trace->Hit(10,large,std::uncaught_exceptions(),false);}};
inline std::unique_ptr<Contraction>ContractionStateCreate(bool large){activeTrace->Hit(11,large);return std::make_unique<Contraction>(Contraction{activeTrace,large});}
struct Selection{Trace*trace=nullptr;bool empty=false;void Clear(){trace->Hit(12);empty=true;}};
struct SelectionSegment{int start=0,end=0;};
struct ForwardRange{int first=0,last=0;};
struct ViewStyle{Trace*trace=nullptr;void ReleaseAllExtendedStyles(){trace->Hit(13);}};
struct View{Trace*trace=nullptr;struct Cache{Trace*trace=nullptr;void Deallocate(){trace->Hit(14);}}llc;void ClearAllTabstops(){trace->Hit(15);}};
struct Surface{Trace*trace;int SupportsFeature(Supports feature){trace->Hit(16,static_cast<int>(feature));return static_cast<int>(feature)%3;}~Surface(){trace->Hit(17,0,std::uncaught_exceptions(),false);}};
struct AutoSurface{Editor*editor;std::unique_ptr<Surface>surface;explicit AutoSurface(const Editor*);~AutoSurface();Surface*operator->(){return surface.get();}};
struct Editor{
 Trace trace;Document*pdoc=nullptr;Document*requested=nullptr;std::shared_ptr<ModelState>modelState;std::unique_ptr<Contraction>pcs;Selection sel;SelectionSegment targetRange{10,20};std::array<Sci::Position,2>braces{13,17};ViewStyle vs;View view;ForwardRange hotspot{3,8};Sci::Position hoverIndicatorPos=10;std::optional<int>scrollToAfterWrap{3};
 Editor(){trace.owner=this;activeTrace=&trace;pdoc=new Document(DocumentOption::Default);pdoc->refs=3;pdoc->watchers=1;modelState=std::make_shared<ModelState>();modelState->trace=&trace;pcs=ContractionStateCreate(false);sel.trace=vs.trace=view.trace=view.llc.trace=&trace;trace.events.clear();}
 ~Editor(){modelState.reset();pcs.reset();for(auto*document:documents)delete document;documents.clear();nextID=0;}
 void SetRepresentations(){trace.Hit(18);}void SetAnnotationHeights(Sci::Line first,Sci::Line end){trace.Hit(19,static_cast<int>(first),end);}void NeedWrapping(){trace.Hit(20);}void SetScrollBars(){trace.Hit(21);}void Redraw(){trace.Hit(22);}
 void SetDocPointer(Document*document);int SupportsFeature(Supports feature);
};
AutoSurface::AutoSurface(const Editor*owner):editor(const_cast<Editor*>(owner)){editor->trace.Hit(23);surface=std::make_unique<Surface>();surface->trace=&editor->trace;}
AutoSurface::~AutoSurface(){editor->trace.Hit(24,0,std::uncaught_exceptions(),false);}


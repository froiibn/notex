using namespace Scintilla;using namespace Scintilla::Internal;
struct Event{int op;size_t index;std::string text{};bool operator==(const Event&o)const{return op==o.op&&index==o.index&&text==o.text;}};
struct Trace{std::vector<Event>events;int fail=-1;void Hit(int op,size_t index=0,std::string text={}){events.push_back({op,index,std::move(text)});if(static_cast<int>(events.size())==fail)throw std::runtime_error("style message failure");}};
struct Style{
 ColourRGBA fore{0x102030},back{0x405060};FontWeight weight=FontWeight::Normal;FontStretch stretch=FontStretch::Normal;
 bool italic=false,eolFilled=false,underline=false,visible=true,changeable=true,hotspot=false,checkMonospaced=false;
 int size=1234;enum class CaseForce{mixed,upper,lower,camel};CaseForce caseForce=CaseForce::mixed;CharacterSet characterSet=CharacterSet::Default;
 const char*fontName=nullptr;std::shared_ptr<std::string>fontStorage;char invisibleRepresentation[5]={'x','?','?','?',0};
};
struct ViewStyle{Trace*trace=nullptr;std::vector<Style>styles=std::vector<Style>(32);
 void EnsureStyle(size_t index){trace->Hit(0,index);if(index>=styles.size())styles.resize(index+1);}
 void SetStyleFontName(int index,const char*name){trace->Hit(1,index,name);auto&style=styles[index];style.fontStorage=std::make_shared<std::string>(name);style.fontName=style.fontStorage->c_str();}
};
struct Document{Trace*trace=nullptr;bool folder=true;void SetCaseFolder(void*){trace->Hit(2);folder=false;}};
struct Editor{Trace trace;ViewStyle vs;Document document;Document*pdoc=&document;int redraws=0;Editor(){vs.trace=document.trace=&trace;}
 void InvalidateStyleRedraw(){trace.Hit(3);++redraws;}
 sptr_t StringResult(sptr_t out,const char*text){const auto length=text?std::strlen(text):0;trace.Hit(4,length,text?text:"");if(out&&text)std::memcpy(reinterpret_cast<char*>(out),text,length+1);return length;}
 void StyleSetMessage(Message iMessage,uptr_t wParam,sptr_t lParam);sptr_t StyleGetMessage(Message iMessage,uptr_t wParam,sptr_t lParam);
};
inline const char*ConstCharPtrFromSPtr(sptr_t value){return reinterpret_cast<const char*>(value);}

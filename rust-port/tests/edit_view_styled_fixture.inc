using namespace Scintilla;using Scintilla::Internal::Point;using Scintilla::Internal::PRectangle;using Scintilla::Internal::XYPOSITION;
enum class DrawPhase{none=0,back=1,text=4};
struct Event{int operation=0,font=0,phase=0;PRectangle rectangle{};double y=0;std::string text{};};
struct Trace{std::vector<Event>events;int fail=-1,calls=0;void(*onWidth)(void*)=nullptr;void *context=nullptr;void Add(Event event){events.push_back(std::move(event));if(calls++==fail)throw std::runtime_error("styled native binding failure");}};
struct Font{int identity=0;};struct Style{std::shared_ptr<Font>font=std::make_shared<Font>();};
struct ViewStyle{std::vector<Style>styles=std::vector<Style>(64);double maxAscent=11.25;ViewStyle(){for(size_t i=0;i<styles.size();++i)styles[i].font->identity=static_cast<int>(i);}};
struct Surface{Trace *trace;explicit Surface(Trace&t):trace(&t){}double WidthText(const Font*font,std::string_view text){const int identity=font->identity;trace->Add({1,identity,0,PRectangle(),0,std::string(text)});if(trace->onWidth)trace->onWidth(trace->context);double width=identity/10.0;for(unsigned char ch:text)width+=(ch%7)*0.875;return width;}};
void DrawTextNoClipPhase(Surface *surface,PRectangle rectangle,const Style&style,double y,std::string_view text,DrawPhase phase){surface->trace->Add({2,style.font->identity,static_cast<int>(phase),rectangle,y,std::string(text)});}
class EditView{public:int lineWidthMaxSeen=0;void UpdateMaxWidth(double width)noexcept;};

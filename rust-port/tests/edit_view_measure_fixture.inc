using namespace Scintilla;
using XYPOSITION=double;using XWidth=float;
constexpr size_t lengthStartSubdivision=300;constexpr int StyleControlChar=36;
struct Event{int op=0;ptrdiff_t first=0,second=0;double real=0;std::string text{};bool operator==(const Event&o)const{return op==o.op&&first==o.first&&second==o.second&&real==o.real&&text==o.text;}};
struct Trace{std::vector<Event> events;std::mutex mutex;int fail=-1,calls=0;void Add(Event e){std::lock_guard<std::mutex>lock(mutex);events.push_back(std::move(e));if(calls++==fail)throw std::runtime_error("measurement binding failure");}};
struct Font{int value;explicit Font(int v):value(v){} };
struct Representation{std::string stringRep;RepresentationAppearance appearance=RepresentationAppearance::Blob;};
struct ViewStyle{struct Style{bool visible=true;double spaceWidth=6.25;char invisibleRepresentation[8]{};std::shared_ptr<Font> font;};std::vector<Style> styles=std::vector<Style>(64);TabDrawMode tabDrawMode=TabDrawMode::LongArrow;int controlCharWidth=0,ctrlCharPadding=3;};
struct BidiData{std::vector<std::shared_ptr<Font>> stylesFonts=std::vector<std::shared_ptr<Font>>(513);std::vector<double> widthReprs=std::vector<double>(513,77);};
struct LineLayout{Trace *trace;std::vector<unsigned char> styles=std::vector<unsigned char>(513);std::vector<char> chars=std::vector<char>(513);std::vector<float> widths=std::vector<float>(513,-17);int numCharsInLine=0;std::unique_ptr<BidiData>bidiData;
 explicit LineLayout(Trace &t):trace(&t){}XWidth *PositionsFor(int start){return widths.data()+start;}
 void EnsureBidiData(){trace->Add({4});if(!bidiData)bidiData=std::make_unique<BidiData>();}
 double GetWidth(int end,int start)const{trace->Add({5,end,start});return (end-start)*5.125;}
};
struct TextSegment{int start,length;const Representation *representation;TextSegment(int s,int n,const Representation*r=nullptr):start(s),length(n),representation(r){} };
struct Surface{};
struct SpecialRepresentations{Trace *trace;Representation repr;explicit SpecialRepresentations(Trace&t):trace(&t){}const Representation *RepresentationFromCharacter(std::string_view text)const{trace->Add({3,0,0,0,std::string(text)});return !text.empty()&&static_cast<unsigned char>(text[0])%2==0?&repr:nullptr;}};
struct EditModel{Trace *trace;bool bidi=false;std::unique_ptr<SpecialRepresentations>reprs;explicit EditModel(Trace&t):trace(&t),reprs(std::make_unique<SpecialRepresentations>(t)){}bool BidirectionalEnabled()const{trace->Add({2});return bidi;}};
inline int UTF8DrawBytes(const char *text,size_t length){const unsigned char ch=*text;const int width=ch<0x80?1:ch<0xe0?2:ch<0xf0?3:4;return width<=static_cast<int>(length)?width:1;}
struct IPositionCache{Trace *trace;Representation *mutate=nullptr;explicit IPositionCache(Trace&t):trace(&t){}void MeasureWidths(Surface *,const ViewStyle&,unsigned int style,bool unicode,std::string_view text,double *positions,bool multi){trace->Add({1,style,static_cast<ptrdiff_t>(unicode)+static_cast<ptrdiff_t>(multi)*2,0,std::string(text)});double x=0;for(size_t i=0;i<text.length();++i){x+=(static_cast<unsigned char>(text[i])%7+1)*0.7345678901;positions[i]=x;}if(mutate){mutate->stringRep.resize(std::max<size_t>(1,mutate->stringRep.length()-1));mutate->appearance=RepresentationAppearance::Plain;}}};
class EditView{public:void UpdateBidiData(const EditModel&,const ViewStyle&,LineLayout*);};
struct Scene{Trace trace;ViewStyle style;LineLayout line;EditModel model;Surface surface;IPositionCache cache;EditView view;Representation representation;std::vector<TextSegment>segments;std::atomic<uint32_t>next{0};Scene():line(trace),model(trace),cache(trace){for(size_t index=0;index<style.styles.size();++index)style.styles[index].font=std::make_shared<Font>(static_cast<int>(index));representation.stringRep="Control";}};

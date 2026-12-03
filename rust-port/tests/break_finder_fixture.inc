enum class EncodingFamily{eightBit,unicode,dbcs};
using Scintilla::Internal::UTF8IsAscii;
struct ForwardRange{ptrdiff_t first,last;ForwardRange(ptrdiff_t first=0,ptrdiff_t last=0):first(first),last(last){}ptrdiff_t First()const{return first;}ptrdiff_t Last()const{return last;}};
struct Representation{int identity;};
struct TextSegment{int start,length;const Representation *representation;TextSegment(int start,int length,const Representation *representation=nullptr):start(start),length(length),representation(representation){}};
struct LineLayout{std::vector<char>chars;std::vector<unsigned char>styles;mutable std::vector<float>positions;void SetValue(int position,float value)const noexcept{positions[position]=value;}};
struct SpecialRepresentations{
	std::map<std::string,Representation> values;
	bool MayContain(unsigned char byte)const{for(const auto &entry:values)if(!entry.first.empty()&&static_cast<unsigned char>(entry.first[0])==byte)return true;return false;}
	bool ContainsCrLf()const{return values.count("\r\n")!=0;}
	const Representation *GetRepresentation(std::string_view bytes)const{const auto found=values.find(std::string(bytes));return found==values.end()?nullptr:&found->second;}
};
struct Document {
	LineLayout *layout;EncodingFamily family;bool mutate;int fail;mutable int steps=0;mutable std::vector<BreakEvent>events;
	void Action(int op,ptrdiff_t first,ptrdiff_t second)const{events.push_back({op,first,second});if(steps++==fail)throw std::runtime_error("break provider failure");if(mutate&&steps==1&&layout->styles.size()>5)layout->styles[4]=static_cast<unsigned char>(layout->styles[3]+1);}
	int DBCSDrawBytes(std::string_view bytes)const{Action(0,bytes.size(),static_cast<unsigned char>(bytes[0]));return std::min<int>((static_cast<unsigned char>(bytes[0])>=128)?2:1,bytes.size());}
	ptrdiff_t SafeSegment(std::string_view bytes)const{Action(1,bytes.size(),0);return bytes.size()>3?bytes.size()-3:bytes.size();}
};
static const Document *activeDocument=nullptr;
int UTF8DrawBytes(const char *bytes,ptrdiff_t length){activeDocument->Action(2,length,static_cast<unsigned char>(bytes[0]));const auto first=static_cast<unsigned char>(bytes[0]);return std::min<int>(first>=0xF0?4:first>=0xE0?3:first>=0xC0?2:1,static_cast<int>(length));}
class Selection;struct ViewStyle;
using XYPOSITION=double;using XWidth=float;using SingleByteWidths=XWidth[256];
constexpr int lengthStartSubdivision=300;
#include "notex_break_finder_class.inc"
BreakFinder::BreakFinder(const LineLayout *layout,const Selection *,ForwardRange range,ptrdiff_t,double,BreakFor,const Document *document,const SpecialRepresentations *representations,const ViewStyle *):ll(layout),lineRange(range),nextBreak(static_cast<int>(range.First())),saeCurrentPos(0),saeNext(0),subBreak(-1),pdoc(document),encodingFamily(document->family),preprs(representations){}
BreakFinder::~BreakFinder()noexcept=default;

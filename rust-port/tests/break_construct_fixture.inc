using namespace Scintilla;
using Scintilla::Internal::Selection;using Scintilla::Internal::SelectionRange;using Scintilla::Internal::SelectionSegment;
enum class EncodingFamily{eightBit,unicode,dbcs};
struct ForwardRange{ptrdiff_t first,last;ForwardRange(ptrdiff_t first=0,ptrdiff_t last=0):first(first),last(last){}ptrdiff_t First()const{return first;}ptrdiff_t Last()const{return last;}};
struct Range{ptrdiff_t first,last;explicit Range(ForwardRange range):first(range.first),last(range.last){}};
struct Frame {
	std::vector<ConstructEvent>events;bool mutate=false;
	void Read(int op,ptrdiff_t first=0,ptrdiff_t second=0){events.push_back({op,first,second});}
};
struct LineLayout{
	Frame &frame;std::vector<unsigned char>styles;int edgeColumn;
	int numCharsInLine=19;
	double GetPosition(ptrdiff_t index)const noexcept{return index*2.75;}
	double XInLine(ptrdiff_t)const noexcept;
	int FindBefore(double start,Range range)const{frame.Read(0,static_cast<ptrdiff_t>(start),range.last);return std::min<int>(static_cast<int>(start),static_cast<int>(range.last));}
};
struct IDecoration{virtual ~IDecoration()=default;virtual int Indicator()const=0;virtual ptrdiff_t EndRun(ptrdiff_t)const=0;};
struct Decoration final:IDecoration{
	Frame &frame;int id;std::vector<ptrdiff_t>ends;LineLayout &layout;
	Decoration(Frame &frame,int id,std::vector<ptrdiff_t>ends,LineLayout &layout):frame(frame),id(id),ends(std::move(ends)),layout(layout){}
	int Indicator()const override{frame.Read(1,id);return id;}
	ptrdiff_t EndRun(ptrdiff_t position)const override{frame.Read(2,id,position);if(frame.mutate)layout.edgeColumn=11;for(auto end:ends)if(end>position)return end;return position+100;}
};
struct Decorations {Frame &frame;std::vector<const IDecoration*>view;const std::vector<const IDecoration*> &View(){frame.Read(3);return view;}};
struct Document{
	Frame &frame;Decorations *decorations;
	EncodingFamily CodePageFamily()const{frame.Read(4);return EncodingFamily::unicode;}
	ptrdiff_t MovePositionOutsideChar(ptrdiff_t position,int direction)const{frame.Read(5,position,direction);return position+direction;}
};
struct ViewStyle{
	struct{CaretStyle style;}caret;
	bool indicatorsSetFore,inside;
	struct Indicator{bool fore;bool OverridesTextFore()const{return fore;}};
	std::vector<Indicator>indicators;
	bool DrawCaretInsideSelection(bool,bool)const{return inside;}
};
struct SpecialRepresentations{};struct TextSegment;
using XYPOSITION=double;using SingleByteWidths=float[256];
#include "notex_break_finder_class.inc"
BreakFinder::~BreakFinder()noexcept=default;

using Scintilla::TabDrawMode;
using Scintilla::LineCache;
using XYPOSITION=double;
using XWidth=float;
using Scintilla::Internal::Point;
struct Range {ptrdiff_t start,end;Range(ptrdiff_t a,ptrdiff_t b):start(a),end(b){}};
struct ForwardRange{};
enum class PointEnd {lineEnd=1,subLineEnd=2};
class Document;
using Scintilla::Wrap;
struct BidiData {std::vector<double> widthReprs;void Resize(size_t length){widthReprs.resize(length+1);}};
struct ViewStyle {struct Style {bool italic=false;};std::vector<Style> styles=std::vector<Style>(256);TabDrawMode tabDrawMode=TabDrawMode::LongArrow;double tabWidth=8.25,lastSegItalicsOffset=2.125;};
struct TabStopProvider {virtual ~TabStopProvider()=default;virtual double NextTabstopPos(Sci::Line,double,double)const noexcept=0;};
struct LayoutEvent {unsigned int kind;ptrdiff_t index;double value;bool operator==(const LayoutEvent &other)const{return kind==other.kind&&index==other.index&&value==other.value;}};
class XPositions {
public:
	std::vector<float> measured;
	std::vector<double> positions;
	std::vector<LayoutEvent> events;
	double mean=0;
	void SetSize(size_t size){positions.resize(size);measured.resize(size);}
	float GetValue(ptrdiff_t index)const{return measured[index];}
	void SetWidthMean(double value){events.push_back({0,0,value});mean=value;}
	void SetPosition(int index,double value){events.push_back({1,index,value});positions[index]=value;}
};
#define private public
#include "notex_line_layout_class.inc"
#undef private
LineLayout::LineLayout(Sci::Line number,int length):lineNumber(number){Resize(length);}
Sci::Line LineLayout::LineNumber()const noexcept{return lineNumber;}
struct SignificantLines {Sci::Line lineCaret,lineTop,linesOnScreen;LineCache level;bool LineMayCache(Sci::Line line)const noexcept;};
struct ScreenLine {const LineLayout *ll;size_t start,len;double tabWidth,minimum;size_t RepresentationCount()const;double TabPositionAfter(double)const;double TabWidthMinimumPixels()const{return minimum;}double TabWidth()const{return tabWidth;}};

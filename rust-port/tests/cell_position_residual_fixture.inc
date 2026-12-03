struct Substance {
 std::string text{};Sci::Position base=0;
 char Raw(Sci::Position position)const noexcept {const auto index=position-base;return index<0||static_cast<size_t>(index)>=text.size()?0:text[static_cast<size_t>(index)];}
 char ValueAt(Sci::Position position)const noexcept {events.emplace_back(6,position);return Raw(position);}
};
struct CellBuffer {
 Substance substance;std::vector<Sci::Position>starts;LineEndType mode;
 Sci::Line Lines()const noexcept {events.emplace_back(0,0);return starts.size();}
 Sci::Position Length()const noexcept {events.emplace_back(1,0);return substance.base+substance.text.size();}
 Sci::Position LineStart(Sci::Line line)const noexcept {events.emplace_back(2,line);return line<0?0:static_cast<size_t>(line)>=starts.size()?substance.base+substance.text.size():starts[static_cast<size_t>(line)];}
 LineEndType GetLineEndTypes()const noexcept {events.emplace_back(3,0);return mode;}
 unsigned char UCharAt(Sci::Position position)const noexcept {events.emplace_back(4,position);return static_cast<unsigned char>(substance.Raw(position));}
 char CharAt(Sci::Position position)const noexcept {events.emplace_back(5,position);return substance.Raw(position);}
 Sci::Position LineEnd(Sci::Line line)const noexcept;
 bool UTF8LineEndOverlaps(Sci::Position position)const noexcept;
};
enum class PointEnd {start=0,lineEnd=1,subLineEnd=2,endEither=3};
struct Point {double x=0,y=0;Point()=default;Point(double x_,double y_):x(x_),y(y_) {}};
struct Range {int start,end;};
struct LineLayout {
 std::unique_ptr<int[]>lineStarts;int lines,numCharsBeforeEOL,numCharsInLine;double wrapIndent,widthFactor;
 LineLayout(const std::vector<int>&starts,int rows,int visible,int total,double indent,double factor):lines(rows),numCharsBeforeEOL(visible),numCharsInLine(total),wrapIndent(indent),widthFactor(factor){if(rows>1){lineStarts=std::make_unique<int[]>(rows);std::copy(starts.begin(),starts.end(),lineStarts.get());}}
 enum class Scope {visibleOnly,includeEnd};
 int LineStart(int line)const noexcept {if(line<=0)return 0;return line>=lines||!lineStarts?numCharsInLine:lineStarts[line];}
 int LineLastVisible(int line,Scope scope)const noexcept {if(line<0)return 0;if(line>=lines-1||!lineStarts)return scope==Scope::visibleOnly?numCharsBeforeEOL:numCharsInLine;return lineStarts[line+1];}
 Range SubLineRange(int line,Scope scope)const noexcept {return {LineStart(line),LineLastVisible(line,scope)};}
 double GetWidth(int end,int start)const noexcept {events.emplace_back(7,end);events.emplace_back(8,start);return (static_cast<double>(end)*(end+0.5)-static_cast<double>(start)*(start+0.5))/9.0*widthFactor;}
 Point PointFromPosition(int position,int height,PointEnd pe)const noexcept;
};

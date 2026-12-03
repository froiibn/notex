using XYPOSITION=double;
constexpr int CpUtf8=65001;
enum class Wrap{None,Word,Char,WhiteSpace};
struct Document{
 int dbcsCodePage=0;ptrdiff_t start=0,len=0;
 mutable std::vector<std::array<ptrdiff_t,4>>trace;
 ptrdiff_t NextPosition(ptrdiff_t pos,int direction)const noexcept{trace.push_back({0,pos,direction,0});return std::clamp(pos+direction,start,start+len);}
 ptrdiff_t MovePositionOutsideChar(ptrdiff_t pos,int direction)const noexcept{trace.push_back({1,pos,direction,0});return pos;}
};
bool DiscardLastCombinedCharacter(std::string_view&prefix)noexcept{
 if(prefix.size()>1){prefix.remove_suffix(1);return discardTrue;}return false;
}
struct LineLayout{
 std::unique_ptr<char[]>chars;std::unique_ptr<unsigned char[]>styles;std::vector<double>positions;
 ptrdiff_t numCharsInLine=0;double wrapIndent=0;int lines=713;int failAfter=-1;std::vector<ptrdiff_t>starts;
 double GetPosition(ptrdiff_t i)const noexcept{return positions[i];}
 void AddLineStart(ptrdiff_t i){if(static_cast<int>(starts.size())==failAfter)throw std::runtime_error("add-line");starts.push_back(i);lines+=2;}
 void WrapLine(const Document*,ptrdiff_t,Wrap,double);
};

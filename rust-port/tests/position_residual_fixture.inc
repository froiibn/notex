using XYPOSITION=double;using XWidth=float;
struct Interval{double left,right;};
struct Font{int id;};
template<class T>struct NativeVector{
 std::vector<T> data;
 void resize(size_t n){Event(n);data.resize(n);}
 T&operator[](size_t i){return data[i];}const T&operator[](size_t i)const{return data[i];}
};
struct BidiData{NativeVector<std::shared_ptr<Font>> stylesFonts;NativeVector<double>widthReprs;void Resize(size_t);};
struct XPositions{
 std::vector<float>positions=std::vector<float>(257);double characterWidthMean=0;
 void Clear(size_t);double GetPosition(Sci::Position)const noexcept;double GetWidth(Sci::Position,Sci::Position)const noexcept;
 Interval Span(int,int)const noexcept;Interval SpanByte(int)const noexcept;
};
struct LineLayout:XPositions{
 enum class ValidLevel{invalid,checkTextAndStyle,positions,lines};
 int maxLineLength=255;std::unique_ptr<BidiData>bidiData=std::make_unique<BidiData>();
 void ClearPositions();
};
struct ScreenLine{const LineLayout*ll;size_t start;const Font*FontOfPosition(size_t)const;double RepresentationWidth(size_t)const;};
using Scintilla::LineCache;
struct LineLayoutCache{LineCache level;LineLayout::ValidLevel maxValidity;int styleClock;LineLayoutCache();};
struct NativePartitionStorage{ptrdiff_t last=-1;void ReAllocate(ptrdiff_t n){Event(n);last=n;}};
struct Partition{
 NativePartitionStorage body;
#ifdef NOTEX_POSITION_RESIDUAL_PORT
#include "notex_partition_reallocate.inc"
#else
#include "notex_reference_partition_reallocate.inc"
#endif
};

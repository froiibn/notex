#include <algorithm>
#include <array>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <utility>
#include <vector>
#define Scintilla NotexReferenceScintilla
#include "ScintillaTypes.h"
#include "../../scintilla/src/UniConversion.h"
#undef Scintilla
namespace Sci {using Position=ptrdiff_t;using Line=ptrdiff_t;}
namespace {
using namespace NotexReferenceScintilla;
using namespace NotexReferenceScintilla::Internal;
struct Base;
struct SplitView {const char *segment1;size_t length1;const char *segment2;size_t length;};
struct Buffer {
	Base *owner;int kind;
	std::string bytes;
	size_t gap;
	std::vector<char> physical;
	Buffer(Base *owner_,int kind_,std::string bytes_,size_t gap_):owner(owner_),kind(kind_),bytes(std::move(bytes_)),gap(gap_),physical(bytes.size()+5) {
		for(size_t index=0;index<bytes.size();++index)physical[index+(index>=gap?5:0)]=bytes[index];
	}
	Sci::Position Length() const noexcept{return bytes.size();}
	size_t GapPosition() const noexcept{return gap;}
	const char *ElementPointer(size_t position) const noexcept{return physical.data()+position+(position>=gap?5:0);}
	char ValueAt(Sci::Position position) const noexcept{return position>=0 && static_cast<size_t>(position)<bytes.size()?bytes[position]:0;}
	void ReAllocate(Sci::Position size);
	void GetRange(char *output,Sci::Position position,Sci::Position length) const;
};
struct LineData {
	Base *owner;LineCharacterIndexType active;
	std::vector<Sci::Position> starts{0,3,7};
	LineCharacterIndexType LineCharacterIndex() const noexcept{return active;}
	Sci::Line Lines() const noexcept{return starts.size()-1;}
	Sci::Position LineStart(Sci::Line line) const noexcept{return line>=0 && static_cast<size_t>(line)<starts.size()?starts[line]:0;}
	void Init();void AllocateLines(Sci::Line);void InsertText(Sci::Line,Sci::Position);
	bool AllocateLineCharacterIndex(LineCharacterIndexType,Sci::Line);
	void SetLineStart(Sci::Line,Sci::Position);
	void InsertLine(Sci::Line,Sci::Position,bool);
};
struct Undo {Base *owner;void SetSavePoint();void DropUndoSequence() noexcept;};
struct History {
	Base *owner;void SetSavePoint();
	int EditionAt(Sci::Position position) const noexcept{return static_cast<int>(position)+31;}
	Sci::Position EditionEndRun(Sci::Position position) const noexcept{return position+71;}
	unsigned int EditionDeletesAt(Sci::Position position) const noexcept{return static_cast<unsigned int>(position)|0x80000000U;}
	Sci::Position EditionNextDelete(Sci::Position position) const noexcept{return position+91;}
};
struct Base {
	bool largeDocument,hasStyles,utf8Substance,collectingUndo=true;
	LineEndType utf8LineEnds;
	Buffer substance,style;
	std::unique_ptr<LineData> plv;
	std::unique_ptr<Undo> uh=std::make_unique<Undo>(Undo{this});
	std::unique_ptr<History> changeHistory;
	using Event=std::tuple<int,Sci::Position,Sci::Position,int,int,bool,std::vector<Sci::Position>>;
	mutable std::vector<Event> events;
	int fail=-1;bool tweak=false;
	Base(int flags,std::string bytes,size_t gap):largeDocument(flags&1),hasStyles(flags&2),utf8Substance(flags&4),utf8LineEnds(flags&8?LineEndType::Unicode:LineEndType::Default),
		substance(this,15,bytes,gap),style(this,17,bytes,gap),plv(std::make_unique<LineData>(LineData{this,static_cast<LineCharacterIndexType>((flags>>4)&3)})) {
		if(flags&64)changeHistory=std::make_unique<History>(History{this});
	}
	void Record(int operation,Sci::Position a=0,Sci::Position b=0,bool canThrow=true) const {
		events.emplace_back(operation,a,b,static_cast<int>(utf8LineEnds),static_cast<int>(plv->active),collectingUndo,plv->starts);
		if(canThrow && static_cast<int>(events.size())-1==fail)throw std::runtime_error("native cell control failure");
	}
	Sci::Position Length() const noexcept{return substance.Length();}
	Sci::Line Lines() const noexcept{return plv->Lines();}
	void RecalculateIndexLineStarts(Sci::Line first,Sci::Line last){Record(8,first,last);}
	void InsertLine(Sci::Line line,Sci::Position position,bool atStart){plv->InsertLine(line,position,atStart);}
};
thread_local Base *current=nullptr;
namespace Platform {void DebugPrintf(const char *format,...) noexcept{current->Record(std::strstr(format,"Style")?51:50,0,0,false);}}
void Buffer::ReAllocate(Sci::Position size){owner->Record(kind,size);}
void Buffer::GetRange(char *output,Sci::Position position,Sci::Position length) const {owner->Record(kind+30,position,length,false);if(length)std::memcpy(output,bytes.data()+position,length);}
void LineData::Init(){starts={0,0};owner->Record(27);}
void LineData::AllocateLines(Sci::Line lines){owner->Record(28,lines);}
void LineData::InsertText(Sci::Line line,Sci::Position delta){for(size_t i=line+1;i<starts.size();++i)starts[i]+=delta;owner->Record(29,line,delta);}
bool LineData::AllocateLineCharacterIndex(LineCharacterIndexType request,Sci::Line lines){const auto old=active;active=static_cast<LineCharacterIndexType>(static_cast<int>(active)|static_cast<int>(request));owner->Record(7,static_cast<int>(request),lines);return old!=active;}
void LineData::SetLineStart(Sci::Line line,Sci::Position position){starts[line]=position;owner->Record(31,line,position);}
void LineData::InsertLine(Sci::Line line,Sci::Position position,bool atStart){starts.insert(starts.begin()+line,position);owner->Record(atStart?32:33,line,position);}
void Undo::SetSavePoint(){owner->Record(9);}
void Undo::DropUndoSequence() noexcept{if(owner->tweak)owner->collectingUndo=!owner->collectingUndo;owner->Record(22,0,0,false);}
void History::SetSavePoint(){owner->Record(11);}

#define DECLARE_CELL \
    using Base::Base; \
    void SetLineEndTypes(LineEndType);void AllocateLineCharacterIndex(LineCharacterIndexType);void SetSavePoint();void Allocate(Sci::Position); \
    Sci::Position LineStart(Sci::Line) const noexcept;int EditionAt(Sci::Position) const noexcept;Sci::Position EditionEndRun(Sci::Position) const noexcept; \
    unsigned int EditionDeletesAt(Sci::Position) const noexcept;Sci::Position EditionNextDelete(Sci::Position) const noexcept;bool SetUndoCollection(bool) noexcept; \
    void ResetLineEnds();void GetCharRange(char *,Sci::Position,Sci::Position) const;void GetStyleRange(unsigned char *,Sci::Position,Sci::Position) const;SplitView AllView() const noexcept;
namespace Original {
struct CellBuffer:Base {DECLARE_CELL};
#include "notex_reference_cell_control.inc"
}
namespace Port {
struct CellBuffer:Base {DECLARE_CELL};
#include "notex_cell_control_adapter.inc"
}
#undef DECLARE_CELL
bool Policies()
{
	for(int flags=0;flags<128;++flags) for(int operation=0;operation<11;++operation) for(Sci::Position argument:std::array<Sci::Position,7>{-1,0,1,2,3,8,2147483648LL}) for(int fail:{-1,0,2,5}) {
		Original::CellBuffer original(flags,"a\r\nb\xC2\x85z\xE2\x80\xA8",3);Port::CellBuffer port(flags,"a\r\nb\xC2\x85z\xE2\x80\xA8",3);
		original.fail=port.fail=fail;original.tweak=port.tweak=flags&1;
		Sci::Position a=0,b=0;std::string errorA,errorB;
		const auto run=[&](auto &cells,Sci::Position &value){switch(operation){
			case 0:cells.SetLineEndTypes(static_cast<LineEndType>(argument));break;
			case 1:cells.AllocateLineCharacterIndex(static_cast<LineCharacterIndexType>(argument&3));break;
			case 2:cells.SetSavePoint();break;
			case 3:cells.Allocate(argument);break;
			case 4:value=cells.LineStart(argument);break;
			case 5:value=cells.EditionAt(argument);break;
			case 6:value=cells.EditionEndRun(argument);break;
			case 7:value=cells.EditionDeletesAt(argument);break;
			case 8:value=cells.EditionNextDelete(argument);break;
			case 9:value=cells.SetUndoCollection(argument!=0);break;
			case 10:cells.ResetLineEnds();break;
		}};
		current=&original;try{run(original,a);}catch(const std::exception &error){errorA=error.what();}
		current=&port;try{run(port,b);}catch(const std::exception &error){errorB=error.what();}
		if(a!=b || errorA!=errorB || original.events!=port.events || original.plv->starts!=port.plv->starts || original.utf8LineEnds!=port.utf8LineEnds || original.plv->active!=port.plv->active || original.collectingUndo!=port.collectingUndo){std::fprintf(stderr,"Cell control mismatch flags=%d operation=%d argument=%lld fail=%d\n",flags,operation,static_cast<long long>(argument),fail);return false;}
	}
	return true;
}
bool Ranges()
{
	for(int flags:{0,2})for(Sci::Position position=-2;position<12;++position)for(Sci::Position length=-2;length<12;++length)for(bool styles:{false,true}) {
		Original::CellBuffer original(flags,"abcdefg",3);Port::CellBuffer port(flags,"abcdefg",3);
		std::array<unsigned char,32> first,second;first.fill(77);second.fill(77);
		current=&original;if(styles)original.GetStyleRange(first.data()+3,position,length);else original.GetCharRange(reinterpret_cast<char *>(first.data()+3),position,length);
		current=&port;if(styles)port.GetStyleRange(second.data()+3,position,length);else port.GetCharRange(reinterpret_cast<char *>(second.data()+3),position,length);
		if(first!=second || original.events!=port.events)return false;
	}
	for(size_t length=0;length<32;++length)for(size_t gap=0;gap<=length;++gap) {
		const std::string bytes(length,'x');Original::CellBuffer original(0,bytes,gap);Port::CellBuffer port(0,bytes,gap);
		const auto first=original.AllView(),second=port.AllView();
		if(first.length!=second.length || first.length1!=second.length1 || first.segment1-original.substance.physical.data()!=second.segment1-port.substance.physical.data() || first.segment2-original.substance.physical.data()!=second.segment2-port.substance.physical.data())return false;
	}
	return true;
}
}
extern "C" bool notex_compare_cell_control_reference()
{
	if(!Policies() || !Ranges()){std::fputs("CellBuffer control original comparison failed\n",stderr);return false;}
	std::puts("PASS original CellBuffer bounded reads, allocation/index/savepoint/edition policy and reset replay");return true;
}

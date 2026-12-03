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
#include <type_traits>
#include <utility>
#include <vector>
#define Scintilla NotexReferenceScintilla
#include "ScintillaTypes.h"
#include "Debugging.h"
#include "Position.h"
#include "../../scintilla/src/SplitVector.h"
#include "../../scintilla/src/Partitioning.h"
#include "../../scintilla/src/CellBuffer.h"
#include "../../scintilla/src/UniConversion.h"
#undef Scintilla
namespace NotexReferenceScintilla::Internal {
#define Scintilla NotexReferenceScintilla
#include "notex_reference_line_vector_types.inc"
#undef Scintilla
}
namespace {
using namespace NotexReferenceScintilla;
using namespace NotexReferenceScintilla::Internal;
namespace Lines {
#include "notex_reference_line_index.inc"
#include "notex_reference_line_vector.inc"
}
#include "notex_reference_cell_basic_widths.inc"
struct Base;
struct Observer:PerLine {
	Base *owner;
	explicit Observer(Base *owner_):owner(owner_){}
	void Init() override;void InsertLine(Sci::Line) override;void InsertLines(Sci::Line,Sci::Line) override;void RemoveLine(Sci::Line) override;
};
struct Base {
	bool hasStyles,utf8Substance;
	LineEndType utf8LineEnds;
	SplitVector<char> substance,style;
	std::unique_ptr<ILineVector> plv;
	Observer observer{this};
	using Event=std::tuple<int,Sci::Line,Sci::Line,std::vector<Sci::Position>>;
	mutable std::vector<Event> events;
	int fail=-1;
	Base(int flags,bool large):hasStyles(flags&4),utf8Substance(flags&1),utf8LineEnds(flags&2?LineEndType::Unicode:LineEndType::Default) {
		if(large) plv=std::make_unique<Lines::LineVector<Sci::Position>>();else plv=std::make_unique<Lines::LineVector<int>>();
		plv->Init();plv->SetPerLine(&observer);
		plv->AllocateLineCharacterIndex(static_cast<LineCharacterIndexType>(flags>>3),1);
	}
	Sci::Position Length() const noexcept{return substance.Length();}
	bool MaintainingLineCharacterIndex() const noexcept{return plv->LineCharacterIndex()!=LineCharacterIndexType::None;}
	Sci::Position LineStart(Sci::Line line) const noexcept {if(line<0)return 0;if(line>=plv->Lines())return Length();return plv->LineStart(line);}
	std::vector<Sci::Position> Capture() const {
		std::vector<Sci::Position> state{Length(),style.Length(),plv->Lines(),static_cast<int>(plv->LineCharacterIndex())};
		for(Sci::Position position=0;position<Length();++position)state.push_back(static_cast<unsigned char>(substance.ValueAt(position)));
		for(Sci::Position position=0;position<style.Length();++position)state.push_back(static_cast<unsigned char>(style.ValueAt(position)));
		for(Sci::Line line=0;line<=plv->Lines();++line)state.push_back(plv->LineStart(line));
		for(const auto kind:{LineCharacterIndexType::Utf32,LineCharacterIndexType::Utf16})if(FlagSet(plv->LineCharacterIndex(),kind))
			for(Sci::Line line=0;line<=plv->Lines();++line)state.push_back(plv->IndexLineStart(line,kind));
		return state;
	}
	void Record(int kind,Sci::Line line=0,Sci::Line count=0) const {
		events.emplace_back(kind,line,count,Capture());
		if(static_cast<int>(events.size())-1==fail)throw std::runtime_error("native basic edit failure");
	}
	void GetCharRange(char *output,Sci::Position position,Sci::Position length) const {Record(4,position,length);substance.GetRange(output,position,length);}
	void InsertLine(Sci::Line line,Sci::Position position,bool atStart){plv->InsertLine(line,position,atStart);}
	void RemoveLine(Sci::Line line){plv->RemoveLine(line);}
	bool UTF8LineEndOverlaps(Sci::Position position) const noexcept {
		const unsigned char bytes[]={static_cast<unsigned char>(substance.ValueAt(position-2)),static_cast<unsigned char>(substance.ValueAt(position-1)),static_cast<unsigned char>(substance.ValueAt(position)),static_cast<unsigned char>(substance.ValueAt(position+1))};
		return UTF8IsSeparator(bytes) || UTF8IsSeparator(bytes+1) || UTF8IsNEL(bytes+1);
	}
	bool UTF8IsCharacterBoundary(Sci::Position) const;
	void RecalculateIndexLineStarts(Sci::Line,Sci::Line);
	SplitView AllView() const noexcept {
		const size_t length=substance.Length();size_t length1=substance.GapPosition();if(!length1)length1=length;
		return {substance.ElementPointer(0),length1,substance.ElementPointer(length1)-length1,length};
	}
};
#define CellBuffer Base
#include "notex_reference_cell_measure.inc"
#undef CellBuffer
void Observer::Init(){owner->Record(0);}
void Observer::InsertLine(Sci::Line line){owner->Record(1,line);}
void Observer::InsertLines(Sci::Line line,Sci::Line count){owner->Record(2,line,count);}
void Observer::RemoveLine(Sci::Line line){owner->Record(3,line);}
namespace Original {
struct CellBuffer:Base {using Base::Base;void BasicInsertString(Sci::Position,const char *,Sci::Position);void BasicDeleteChars(Sci::Position,Sci::Position);};
#include "notex_reference_cell_basic.inc"
}
namespace Port {
struct CellBuffer:Base {using Base::Base;void BasicInsertString(Sci::Position,const char *,Sci::Position);void BasicDeleteChars(Sci::Position,Sci::Position);};
#include "notex_cell_basic_adapter.inc"
}
bool Case(const std::string &initial,const std::string &insert,Sci::Position position,Sci::Position removed,int flags,bool large,int failure)
{
	Original::CellBuffer original(flags,large);Port::CellBuffer port(flags,large);
	original.BasicInsertString(0,initial.data(),initial.size());port.BasicInsertString(0,initial.data(),initial.size());
	if(original.Capture()!=port.Capture() || original.events!=port.events){std::fputs("basic edit initialization mismatch\n",stderr);return false;}
	original.events.clear();port.events.clear();original.fail=port.fail=failure;
	std::string a,b;
	try{if(removed>=0)original.BasicDeleteChars(position,removed);else original.BasicInsertString(position,insert.data(),insert.size());}catch(const std::exception &error){a=error.what();}
	try{if(removed>=0)port.BasicDeleteChars(position,removed);else port.BasicInsertString(position,insert.data(),insert.size());}catch(const std::exception &error){b=error.what();}
	if(a!=b || original.events!=port.events || original.Capture()!=port.Capture()) {
		std::fprintf(stderr,"Basic edit mismatch initial=%zu inserted=%zu position=%lld removed=%lld flags=%d large=%d failure=%d\n",initial.size(),insert.size(),static_cast<long long>(position),static_cast<long long>(removed),flags,large,failure);return false;
	}
	return true;
}
}
extern "C" bool notex_compare_cell_basic_reference()
{
	const std::vector<std::string> initial={"","a","\r","\n","a\r\nb","x\xC2\x85y","x\xE2\x80\xA8y","ab\n😀한글\r\n",std::string("\0\xFF\x80",3)};
	const std::vector<std::string> inserted={"","x","\r","\n","\r\n","\xC2","\x85","\xE2\x80","\xA8","😀\n한글","\xFF"};
	for(int flags=0;flags<32;++flags)for(bool large:{false,true})for(const auto &before:initial) {
		for(Sci::Position position=0;position<=static_cast<Sci::Position>(before.size());++position) {
			for(const auto &text:inserted)for(int failure:{-1,0,2}) if(!Case(before,text,position,-1,flags,large,failure))return false;
			for(Sci::Position count=0;count<=static_cast<Sci::Position>(before.size())-position;++count)for(int failure:{-1,0,2})
				if(!Case(before,{},position,count,flags,large,failure))return false;
		}
	}
	std::string bulk;for(int line=0;line<129;++line)bulk+="x\r\n";
	for(int flags=0;flags<32;++flags)for(bool large:{false,true})for(int failure:{-1,0,1,2})
		if(!Case("before\r\nafter",bulk,3,-1,flags,large,failure))return false;
	std::puts("PASS original BasicInsertString/BasicDeleteChars bytes, styles, lines, UTF indices and native callback failures");return true;
}

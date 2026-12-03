#include <algorithm>
#include <array>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <memory>
#include <random>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/UniConversion.h"
#undef Scintilla
namespace Sci {using Position=ptrdiff_t;using Line=ptrdiff_t;}
namespace {
using namespace NotexReferenceScintilla::Internal;
struct CountWidths {
	Sci::Position countBasePlane=0,countOtherPlanes=0;
	void CountChar(int length) noexcept {if(length==4) ++countOtherPlanes;else ++countBasePlane;}
};
#include "notex_reference_cell_measure_widths.inc"
struct Substance {
	std::string bytes;
	char ValueAt(Sci::Position position) const noexcept {return position>=0 && static_cast<size_t>(position)<bytes.size()?bytes[position]:0;}
};
struct Base {
	Substance substance;
	std::vector<Sci::Position> starts;
	using Event=std::tuple<int,Sci::Position,Sci::Position,Sci::Position>;
	mutable std::vector<Event> events;
	int fail=-1;
	struct Lines {Base *owner;void SetLineCharactersWidth(Sci::Line line,CountWidths widths){owner->Record(2,line,widths.countBasePlane,widths.countOtherPlanes);}};
	std::unique_ptr<Lines> plv=std::make_unique<Lines>(Lines{this});
	Sci::Position Length() const noexcept{return substance.bytes.size();}
	void Record(int operation,Sci::Position a,Sci::Position b=0,Sci::Position c=0) const {
		events.emplace_back(operation,a,b,c);
		if(static_cast<int>(events.size())-1==fail) throw std::runtime_error("native measurement failure");
	}
	Sci::Position LineStart(Sci::Line line) const {
		Record(0,line);
		return line>=0 && static_cast<size_t>(line)<starts.size()?starts[line]:Length();
	}
	void GetCharRange(char *output,Sci::Position position,Sci::Position width) const {
		Record(1,position,width);
		if(width) std::memcpy(output,substance.bytes.data()+position,width);
	}
};
namespace Original {
struct CellBuffer:Base {bool UTF8IsCharacterBoundary(Sci::Position) const;void RecalculateIndexLineStarts(Sci::Line,Sci::Line);};
#include "notex_reference_cell_measure.inc"
}
namespace Port {
struct CellBuffer:Base {bool UTF8IsCharacterBoundary(Sci::Position) const;void RecalculateIndexLineStarts(Sci::Line,Sci::Line);};
#include "notex_cell_measure_adapter.inc"
}
bool Boundaries()
{
	Original::CellBuffer original;Port::CellBuffer port;
	for(int pair=0;pair<65536;++pair) {
		original.substance.bytes=port.substance.bytes=std::string{static_cast<char>(pair>>8),static_cast<char>(pair)};
		for(Sci::Position position=0;position<=2;++position) if(original.UTF8IsCharacterBoundary(position)!=port.UTF8IsCharacterBoundary(position)) return false;
	}
	std::mt19937 random(38157);
	for(size_t length=0;length<64;++length) for(int sample=0;sample<100;++sample) {
		std::string bytes(length,'\0');for(char &byte:bytes)byte=static_cast<char>(random()%256);
		original.substance.bytes=port.substance.bytes=bytes;
		for(Sci::Position position=0;position<=static_cast<Sci::Position>(length);++position) if(original.UTF8IsCharacterBoundary(position)!=port.UTF8IsCharacterBoundary(position)) return false;
	}
	return true;
}
bool Recalculate()
{
	for(const std::string& bytes:{std::string{},std::string("a\r\nb\n"),std::string("a\0b\n",4),std::string("한국어\n😀\n\xFF\x80")}) {
		std::vector<Sci::Position> starts{0};
		for(size_t index=0;index<bytes.size();++index) if(bytes[index]=='\n')starts.push_back(index+1);
		starts.push_back(bytes.size());
		for(Sci::Line first=0;first<static_cast<Sci::Line>(starts.size());++first) for(Sci::Line last=first-1;last<static_cast<Sci::Line>(starts.size())-1;++last) for(int failure=-1;failure<20;++failure) {
			Original::CellBuffer original;Port::CellBuffer port;
			original.substance.bytes=port.substance.bytes=bytes;original.starts=port.starts=starts;original.fail=port.fail=failure;
			std::string errorA,errorB;
			try{original.RecalculateIndexLineStarts(first,last);}catch(const std::exception &error){errorA=error.what();}
			try{port.RecalculateIndexLineStarts(first,last);}catch(const std::exception &error){errorB=error.what();}
			if(errorA!=errorB || original.events!=port.events) return false;
		}
	}
	return true;
}
}
extern "C" bool notex_compare_cell_measure_reference()
{
	if(!Boundaries() || !Recalculate()){std::fputs("CellBuffer measurement original comparison failed\n",stderr);return false;}
	std::puts("PASS original CellBuffer UTF8 boundary semantics and index recalculation/native exception order");return true;
}

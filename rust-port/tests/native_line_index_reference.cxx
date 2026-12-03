#include <algorithm>
#include <array>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <stdexcept>
#include <type_traits>
#include <utility>
#include <vector>
#include "Debugging.h"
#include "Position.h"
#include "SplitVector.h"
#include "Partitioning.h"

namespace NotexLineIndexFixture {
namespace NativeOriginal {
using Scintilla::Internal::Partitioning;
#include "notex_reference_line_index.inc"
}
namespace NativePort {
using Scintilla::Internal::Partitioning;
#include "notex_line_index_adapter.inc"
}

namespace Traced {
struct Event {int operation; Sci::Position a,b; bool operator==(const Event &other) const {return operation==other.operation && a==other.a && b==other.b;}};
template<typename T> struct Partitioning {
	std::vector<T> positions{0,0};
	mutable std::array<Event,128> trace{};
	mutable size_t count=0;
	int failure=-1;
	explicit Partitioning(size_t) {}
	void Record(int operation,Sci::Position a=0,Sci::Position b=0) const noexcept {trace[count++]={operation,a,b};}
	void Throw() {if (static_cast<int>(count)-1==failure) throw std::runtime_error("injected native allocation failure");}
	T Partitions() const noexcept {Record(0); return static_cast<T>(positions.size()-1);}
	T PositionFromPartition(T line) const noexcept {Record(1,line);return line>=0 && static_cast<size_t>(line)<positions.size()?positions[line]:0;}
	void InsertPartition(T line,T position) {Record(2,line,position);Throw(); positions.insert(positions.begin()+line,position);}
	void DeleteAll() {Record(3);Throw();positions={0,0};}
	void ReAllocate(ptrdiff_t count_) {Record(4,count_);Throw();positions.reserve(count_+1);}
	void InsertText(T line,T delta) noexcept {Record(5,line,delta);for(size_t index=line+1;index<positions.size();++index)positions[index]+=delta;}
	bool Equal(const Partitioning &other) const {return positions==other.positions && count==other.count && std::equal(trace.begin(),trace.begin()+count,other.trace.begin());}
};
}
namespace TraceOriginal {
using Traced::Partitioning;
#include "notex_reference_line_index.inc"
}
namespace TracePort {
using Traced::Partitioning;
#include "notex_line_index_adapter.inc"
}

namespace {
template<typename T> bool Native()
{
	NativeOriginal::LineStartIndex<T> original;
	NativePort::LineStartIndex<T> port;
	static_assert(sizeof(original)==sizeof(port));
	static_assert(alignof(decltype(original))==alignof(decltype(port)));
	const auto equal=[&]() {
		if (original.refCount!=port.refCount || original.Active()!=port.Active() || original.starts.Partitions()!=port.starts.Partitions()) return false;
		for (T line=0; line<=original.starts.Partitions();++line) {
			if (original.starts.PositionFromPartition(line)!=port.starts.PositionFromPartition(line)) return false;
			if (line<original.starts.Partitions() && original.LineWidth(line)!=port.LineWidth(line)) return false;
		}
		return true;
	};
	if (!equal() || original.Allocate(6)!=port.Allocate(6) || !equal()) return false;
	for (int line=0;line<6;++line) {original.SetLineWidth(line,17+line);port.SetLineWidth(line,17+line);if(!equal())return false;}
	original.AllocateLines(64);port.AllocateLines(64);
	if (!equal() || original.Allocate(9)!=port.Allocate(9) || !equal()) return false;
	original.InsertLines(3,5);port.InsertLines(3,5);
	if (!equal()) return false;
	for (int line=0;line<14;++line) {original.SetLineWidth(line,100+line);port.SetLineWidth(line,100+line);if(!equal())return false;}
	if constexpr (sizeof(T)==8) {original.SetLineWidth(0,3000000000);port.SetLineWidth(0,3000000000);if(!equal())return false;}
	if (original.Release()!=port.Release() || !equal() || original.Release()!=port.Release() || !equal()) return false;
	if (original.Release()!=port.Release() || !equal() || original.Allocate(4)!=port.Allocate(4) || !equal()) return false;
	return true;
}

template<typename T> bool Traces()
{
	for (int operation=0;operation<7;++operation) {
		for (int failure=-1;failure<40;++failure) {
			TraceOriginal::LineStartIndex<T> original;
			TracePort::LineStartIndex<T> port;
			original.starts.positions={0,2,5,9};port.starts.positions={0,2,5,9};
			original.refCount=port.refCount=operation==1?1:0;
			original.starts.failure=port.starts.failure=failure;
			bool threwA=false,threwB=false;Sci::Position a=0,b=0;
			const auto apply=[&](auto &index,Sci::Position &result) {
				switch(operation) {
				case 0:result=index.Allocate(8);break;
				case 1:result=index.Release();break;
				case 2:result=index.LineWidth(1);break;
				case 3:index.SetLineWidth(1,7);break;
				case 4:index.AllocateLines(20);break;
				case 5:index.InsertLines(1,6);break;
				case 6:index.AllocateLines(1);break;
				}
			};
			try {apply(original,a);}catch(const std::exception &){threwA=true;}
			try {apply(port,b);}catch(const std::exception &){threwB=true;}
			// The operands of native LineWidth's subtraction are unsequenced.
			// MSVC reads the current position first, GNU the following position.
			// These nonmutating noexcept getters have no observable native effects;
			// normalize only that pair, while checking every mutation/failure order.
			if (operation==2 || operation==3) {
				if (original.starts.trace[0].a>original.starts.trace[1].a) std::swap(original.starts.trace[0],original.starts.trace[1]);
				if (port.starts.trace[0].a>port.starts.trace[1].a) std::swap(port.starts.trace[0],port.starts.trace[1]);
			}
			if (threwA!=threwB || (!threwA && a!=b) || original.refCount!=port.refCount || !original.starts.Equal(port.starts)) {
				std::fprintf(stderr,"trace mismatch width=%zu operation=%d failure=%d\n",sizeof(T),operation,failure);
				for(size_t index=0;index<std::max(original.starts.count,port.starts.count);++index) {
					const auto x=original.starts.trace[index],y=port.starts.trace[index];
					std::fprintf(stderr,"%zu: original %d %lld %lld / port %d %lld %lld\n",index,x.operation,static_cast<long long>(x.a),static_cast<long long>(x.b),y.operation,static_cast<long long>(y.a),static_cast<long long>(y.b));
				}
				return false;
			}
		}
	}
	return true;
}
}
extern "C" bool notex_compare_line_index_reference()
{
	if (!Native<int>() || !Native<Sci::Position>() || !Traces<int>() || !Traces<Sci::Position>()) {
		std::fputs("LineStartIndex original comparison failed\n",stderr);return false;
	}
	std::puts("PASS original LineStartIndex 32/64-bit positions, widths, allocation, callback ordering and native failure traces");
	return true;
}
} // namespace NotexLineIndexFixture

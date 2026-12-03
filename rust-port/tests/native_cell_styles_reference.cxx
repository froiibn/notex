// The original pure style-byte helpers use this getter-only stand-in; no
// production SplitVector or CellBuffer algorithms are shared by the comparison.
#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <random>
#include <vector>
namespace Sci {using Position=ptrdiff_t;}
namespace NotexCellStylesFixture {
struct ChangedRange {Sci::Position start=-1,end=-1; ChangedRange()=default; ChangedRange(Sci::Position a,Sci::Position b):start(a),end(b){}};
template<typename T> struct SplitVector {Sci::Position size,gap; Sci::Position Length() const {return size;} Sci::Position GapPosition() const {return gap;}};
namespace Original {
#include "notex_reference_cell_styles.inc"
}
namespace Port {
#include "notex_cell_styles_adapter.inc"
}

extern "C" bool notex_compare_cell_styles_reference()
{
	std::mt19937 random(724762);
	for (size_t size=0; size<=256; ++size) {
		for (size_t sample=0; sample<128; ++sample) {
			std::vector<char> first(size+16),second(size+16),input(size+16);
			for (size_t index=0; index<first.size(); ++index) {
				first[index]=second[index]=static_cast<char>(random()%256);
				input[index]=sample%3 ? first[index] : static_cast<char>(random()%256);
			}
			if (size && sample%3) input[random()%size]^=static_cast<char>(1+(random()%255));
			const auto a=Original::CopyBytes(first.data(),input.data(),size,53);
			const auto b=Port::CopyBytes(second.data(),input.data(),size,53);
			if (a.start!=b.start || a.end!=b.end || first!=second) return false;
			const auto equalA=Original::CopyBytes(first.data(),first.data(),size,0);
			const auto equalB=Port::CopyBytes(second.data(),second.data(),size,0);
			if (equalA.start!=equalB.start || equalA.end!=equalB.end) return false;
			const char value=static_cast<char>(sample*2);
			const auto c=Original::SetBytes(first.data(),value,size,17);
			const auto d=Port::SetBytes(second.data(),value,size,17);
			if (c.start!=d.start || c.end!=d.end || first!=second) return false;
			const auto e=Original::SetBytes(first.data(),value,size,17);
			const auto f=Port::SetBytes(second.data(),value,size,17);
			if (e.start!=f.start || e.end!=f.end || first!=second) return false;
		}
	}
	for (Sci::Position size=0; size<128; ++size) {
		for (Sci::Position gap=0; gap<=size; ++gap) {
			const SplitVector<char> style{size,gap};
			for (Sci::Position position=0; position<=size; ++position) {
				for (const Sci::Position length : {0,1,7,128,256}) {
					const auto a=Original::SplitUpdate(style,position,length);
					const auto b=Port::SplitUpdate(style,position,length);
					if (a.length1!=b.length1 || a.length2!=b.length2) return false;
				}
			}
		}
	}
	// Safe additions beyond the original memcpy contract / out-of-range reference.
	std::array<char,8> overlap{'a','b','c','d','e','f','g','h'};
	const auto moved=Port::CopyBytes(overlap.data()+1,overlap.data(),7,10);
	if (overlap!=std::array<char,8>{'a','a','b','c','d','e','f','g'} || moved.start!=10 || moved.end!=16) return false;
	for (const Sci::Position position : {-10,8,9,100}) {
		const auto lengths=Port::SplitUpdate(SplitVector<char>{8,3},position,128);
		if (lengths.length1 || lengths.length2) return false;
	}
	std::puts("PASS original CellBuffer style mutation, unchanged ranges, gap splits and safe bounds");
	return true;
}
} // namespace NotexCellStylesFixture

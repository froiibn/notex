#include <algorithm>
#include <array>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <memory>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Debugging.h"
#include "Position.h"
#include "SplitVector.h"
#include "CellBuffer.h"
namespace {
using namespace Scintilla::Internal;
struct Base {
	bool hasStyles;
	SplitVector<char> style;
	Base(bool enabled,const std::vector<char> &bytes,Sci::Position gap):hasStyles(enabled) {
		style.InsertFromArray(0,bytes.data(),0,bytes.size());
		style.InsertValue(gap,1,0);style.DeleteRange(gap,1);
	}
	std::vector<char> Bytes() const {std::vector<char> bytes(style.Length());if(!bytes.empty())style.GetRange(bytes.data(),0,bytes.size());return bytes;}
};
namespace Original {
#include "notex_reference_cell_styles.inc"
struct CellBuffer:Base {using Base::Base;ChangedRange SetStyles(Sci::Position,const char *,Sci::Position) noexcept;ChangedRange SetStyleFor(Sci::Position,Sci::Position,char) noexcept;};
#include "notex_reference_cell_style_apply.inc"
}
namespace Port {
struct CellBuffer:Base {using Base::Base;ChangedRange SetStyles(Sci::Position,const char *,Sci::Position) noexcept;ChangedRange SetStyleFor(Sci::Position,Sci::Position,char) noexcept;};
#include "notex_cell_style_apply_adapter.inc"
}
}
extern "C" bool notex_compare_cell_style_apply_reference()
{
	for(Sci::Position size=0;size<65;++size)for(Sci::Position gap=0;gap<=size;++gap)for(bool enabled:{false,true})for(bool fill:{false,true}) {
		std::vector<char> bytes(size);for(Sci::Position index=0;index<size;++index)bytes[index]=static_cast<char>(index*37+gap*11);
		for(Sci::Position position:std::array<Sci::Position,5>{-1,0,size/2,size-1,size})for(Sci::Position length:{-1,0,1,3,17,128}) {
			Original::CellBuffer original(enabled,bytes,gap);Port::CellBuffer port(enabled,bytes,gap);
			std::array<char,128> input{};for(size_t index=0;index<input.size();++index)input[index]=size && position>=0 && position+static_cast<Sci::Position>(index)<size?bytes[position+index]:0;
			const Sci::Position extent=position>=0?std::max<Sci::Position>(0,std::min(length,size-position)):0;
			if(extent>0) {
				const auto pattern=(size+gap+position+length)&3;
				if(pattern&1)input[0]^=1;
				if(pattern&2)input[extent-1]^=2;
			}
			const char value=static_cast<char>(size*3+gap*5);
			const auto changed=fill?port.SetStyleFor(position,length,value):port.SetStyles(position,input.data(),length);
			if(enabled && length>0 && position>=size) {
				// Public safety contract: avoid the old implementation's out-of-range
				// reference formation when its clamped helper has no bytes to write.
				if(changed.start!=-1 || changed.end!=-1 || port.Bytes()!=bytes)return false;
			} else {
				const auto expected=fill?original.SetStyleFor(position,length,value):original.SetStyles(position,input.data(),length);
				if(changed.start!=expected.start || changed.end!=expected.end || original.Bytes()!=port.Bytes())return false;
			}
		}
	}
	std::puts("PASS original CellBuffer complete style setters, both gap segments, range merges and safe empty clamps");return true;
}

#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <limits>
#include <map>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include "Position.h"
#include "UniConversion.h"
struct BreakEvent{int op;ptrdiff_t first,second;bool operator==(const BreakEvent &other)const{return op==other.op&&first==other.first&&second==other.second;}};
namespace OriginalBreakFinder {
#include "break_finder_fixture.inc"
#include "notex_reference_break_finder.inc"
}
namespace PortBreakFinder {
#include "break_finder_fixture.inc"
#include "notex_break_finder_adapter.inc"
}
extern "C" bool notex_compare_break_finder_reference(){
	size_t cases=0;uint32_t random=0x5BA1F0;
	for(int sample=0;sample<960;++sample)for(int failure=-1;failure<6;++failure){
		random=random*1664525u+1013904223u;const int length=sample%3==0?static_cast<int>(random%950):static_cast<int>(random%80);
		OriginalBreakFinder::LineLayout before;PortBreakFinder::LineLayout after;before.chars.resize(length+5);after.chars.resize(length+5);before.styles.resize(length+5);after.styles.resize(length+5);before.positions.resize(length+5);after.positions.resize(length+5);
		for(int index=0;index<length;++index){const unsigned char character=sample%5==0?'a':static_cast<unsigned char>((index*71+random)%256);before.chars[index]=after.chars[index]=static_cast<char>(character);before.styles[index]=after.styles[index]=static_cast<unsigned char>(sample%4==0?0:(index/13)%5);}
		OriginalBreakFinder::SpecialRepresentations repsBefore;PortBreakFinder::SpecialRepresentations repsAfter;
		const std::string keys[]{"\r\n",std::string("\0",1),"\t",std::string("\xC2\xA0",2)};
		for(int index=0;index<4;++index)if(sample&(1<<index)){repsBefore.values[keys[index]]={index};repsAfter.values[keys[index]]={index};}
		OriginalBreakFinder::Document docBefore{&before,static_cast<OriginalBreakFinder::EncodingFamily>(sample%3),!!(sample%2),failure};PortBreakFinder::Document docAfter{&after,static_cast<PortBreakFinder::EncodingFamily>(sample%3),!!(sample%2),failure};
		const int start=length>5?sample%4:0;
		OriginalBreakFinder::BreakFinder original(&before,nullptr,{start,length},0,0,OriginalBreakFinder::BreakFinder::BreakFor::Text,&docBefore,&repsBefore,nullptr);
		PortBreakFinder::BreakFinder port(&after,nullptr,{start,length},0,0,PortBreakFinder::BreakFinder::BreakFor::Text,&docAfter,&repsAfter,nullptr);
		for(int position=length;position>=0;position-=7){original.Insert(position);port.Insert(position);original.Insert(position);port.Insert(position);}
		original.saeNext=original.selAndEdge.empty()?-1:original.selAndEdge.front();port.saeNext=port.selAndEdge.empty()?-1:port.selAndEdge.front();
		float singles[256]{};if(sample%3){singles[0]=3.5f;singles[9]=1.25f;singles[200]=-2;singles[201]=std::numeric_limits<float>::quiet_NaN();}
		bool stopped=false;
		for(int step=0;step<length*3+10;++step){
			if(original.More()!=port.More())return false;
			if(!original.More()){stopped=true;break;}
			const bool firstSingle=original.SetNextSingleByteWidth(singles),secondSingle=port.SetNextSingleByteWidth(singles);if(firstSingle!=secondSingle)return false;
			OriginalBreakFinder::activeDocument=&docBefore;PortBreakFinder::activeDocument=&docAfter;
			bool firstThrown=false,secondThrown=false;int firstStart=-1,secondStart=-1,firstLength=-1,secondLength=-1,firstRepr=-1,secondRepr=-1;
			if(!firstSingle){try{const auto result=original.Next();firstStart=result.start;firstLength=result.length;firstRepr=result.representation?result.representation->identity:-1;}catch(const std::runtime_error&){firstThrown=true;}try{const auto result=port.Next();secondStart=result.start;secondLength=result.length;secondRepr=result.representation?result.representation->identity:-1;}catch(const std::runtime_error&){secondThrown=true;}}
			if(firstThrown!=secondThrown||firstStart!=secondStart||firstLength!=secondLength||firstRepr!=secondRepr||original.nextBreak!=port.nextBreak||original.subBreak!=port.subBreak||original.saeNext!=port.saeNext||original.saeCurrentPos!=port.saeCurrentPos||original.selAndEdge!=port.selAndEdge||before.positions!=after.positions||docBefore.events!=docAfter.events){std::fprintf(stderr,"Break finder mismatch sample=%d fail=%d step=%d state=%d/%d range=%d/%d length=%d/%d\n",sample,failure,step,original.nextBreak,port.nextBreak,firstStart,secondStart,firstLength,secondLength);return false;}
			if(firstThrown){stopped=true;break;}
		}
		if(!stopped)return false;
		++cases;
	}
	std::printf("PASS original break finder %zu UTF8/DBCS/style/representation/selection boundaries, cached widths and subdivision traces\n",cases);return true;
}

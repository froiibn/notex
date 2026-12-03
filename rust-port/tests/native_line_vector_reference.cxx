#include <algorithm>
#include <array>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <stdexcept>
#include <tuple>
#include <type_traits>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Debugging.h"
#include "Position.h"
#include "SplitVector.h"
#include "Partitioning.h"
#include "CellBuffer.h"
namespace NotexLineVectorFixture {
namespace Captured {
using Scintilla::Internal::PerLine;
#include "notex_reference_line_vector_types.inc"
}
namespace Original {
using namespace Scintilla;
using namespace Scintilla::Internal;
using Captured::CountWidths;
using Captured::ILineVector;
#include "notex_reference_line_index.inc"
#include "notex_reference_line_vector.inc"
}
namespace Port {
using namespace Scintilla;
using namespace Scintilla::Internal;
using Captured::CountWidths;
using Captured::ILineVector;
#include "notex_line_index_adapter.inc"
#include "notex_line_vector_adapter.inc"
}

namespace {
using namespace Scintilla;
using namespace Scintilla::Internal;
using Captured::CountWidths;
using Captured::ILineVector;
using Snapshot=std::vector<Sci::Position>;
Snapshot Capture(const ILineVector &vector)
{
	Snapshot state{vector.Lines(),static_cast<int>(vector.LineCharacterIndex())};
	for (Sci::Line line=0;line<=vector.Lines();++line) state.push_back(vector.LineStart(line));
	for (const auto kind:{LineCharacterIndexType::Utf32,LineCharacterIndexType::Utf16}) {
		if (FlagSet(vector.LineCharacterIndex(),kind)) {
			for (Sci::Line line=0;line<=vector.Lines();++line) state.push_back(vector.IndexLineStart(line,kind));
			for (Sci::Position position=-2;position<24;++position) state.push_back(vector.LineFromPositionIndex(position,kind));
		}
	}
	for (Sci::Position position=-2;position<24;++position) state.push_back(vector.LineFromPosition(position));
	return state;
}
struct Observer : PerLine {
	ILineVector *owner=nullptr;
	std::vector<std::tuple<int,Sci::Line,Sci::Line,Snapshot>> events;
	int fail=-1;
	void Record(int kind,Sci::Line line=0,Sci::Line count=0) {
		events.emplace_back(kind,line,count,Capture(*owner));
		if (static_cast<int>(events.size())-1==fail) throw std::runtime_error("native per-line failure");
	}
	void Init() override {Record(0);}
	void InsertLine(Sci::Line line) override {Record(1,line);}
	void InsertLines(Sci::Line line,Sci::Line lines) override {Record(2,line,lines);}
	void RemoveLine(Sci::Line line) override {Record(3,line);}
};
std::vector<Snapshot> Exercise(ILineVector &vector,Observer &observer,int flags,bool observing)
{
	std::vector<Snapshot> results;
	observer.owner=&vector;
	if (observing) vector.SetPerLine(&observer);
	const auto save=[&](){results.push_back(Capture(vector));};
	vector.Init();save();
	results.push_back({vector.AllocateLineCharacterIndex(static_cast<LineCharacterIndexType>(flags),vector.Lines())});save();
	vector.InsertText(0,20);vector.SetLineCharactersWidth(0,CountWidths(12,4));save();
	vector.InsertLine(1,7,true);save();
	const Sci::Position positions[]={3,5};
	vector.InsertLines(1,positions,2,false);save();
	for (Sci::Line line=0;line<vector.Lines();++line) vector.SetLineCharactersWidth(line,CountWidths(4,line%2));
	vector.InsertCharacters(1,CountWidths(2,1));save();
	vector.InsertCharacters(1,CountWidths(-1,0));save();
	vector.SetLineStart(2,6);save();
	vector.RemoveLine(2);save();
	vector.AllocateLines(64);vector.AllocateLines(1);save();
	results.push_back({vector.AllocateLineCharacterIndex(static_cast<LineCharacterIndexType>(flags),vector.Lines())});
	results.push_back({vector.ReleaseLineCharacterIndex(static_cast<LineCharacterIndexType>(flags))});save();
	results.push_back({vector.ReleaseLineCharacterIndex(static_cast<LineCharacterIndexType>(flags))});save();
	results.push_back({vector.AllocateLineCharacterIndex(static_cast<LineCharacterIndexType>(3),vector.Lines())});
	for (Sci::Line line=0;line<vector.Lines();++line) vector.SetLineCharactersWidth(line,CountWidths(8,1));
	save();
	vector.Init();save();
	vector.InsertLine(1,1,false);save();
	return results;
}
template<typename T> bool Compare()
{
	static_assert(sizeof(Original::LineVector<T>)==sizeof(Port::LineVector<T>));
	static_assert(alignof(Original::LineVector<T>)==alignof(Port::LineVector<T>));
	for (int flags=0;flags<4;++flags) for (bool observing:{false,true}) for(int fail=-1;fail<7;++fail) {
		Original::LineVector<T> original;
		Port::LineVector<T> port;
		Observer first,second;first.fail=second.fail=fail;
		std::vector<Snapshot> a,b;
		bool threwA=false,threwB=false;
		try {a=Exercise(original,first,flags,observing);} catch(const std::exception &){threwA=true;}
		try {b=Exercise(port,second,flags,observing);} catch(const std::exception &){threwB=true;}
		if (threwA!=threwB || a!=b || first.events!=second.events || Capture(original)!=Capture(port)) {
			std::fprintf(stderr,"LineVector mismatch width=%zu flags=%d observer=%d fail=%d\n",sizeof(T),flags,observing,fail);
			return false;
		}
	}
	return true;
}
}
extern "C" bool notex_compare_line_vector_reference()
{
	if (!Compare<int>() || !Compare<Sci::Position>()) return false;
	std::puts("PASS original LineVector 32/64-bit storage, UTF indices, callbacks, reentrant observation and failures");
	return true;
}
} // namespace NotexLineVectorFixture

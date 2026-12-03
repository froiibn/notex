// Compare exact EOL conversion bytes, edit notifications and undo groups.
#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "ScintillaTypes.h"
#include "Position.h"

namespace NotexDocumentEolControllerFixture {

using Scintilla::EndOfLine;

struct SplitView {
	const char *segment1;
	const char *segment2;
	size_t length1;
	size_t length;
};

struct CellBuffer {
	std::string bytes;
	size_t gap;
	mutable std::vector<char> storage;
	char CharAt(Sci::Position pos) const noexcept {
		return pos >= 0 && pos < static_cast<Sci::Position>(bytes.size()) ? bytes[pos] : 0;
	}
	SplitView AllView() const {
		constexpr size_t gapSize = 11;
		const auto split = std::min(gap, bytes.size());
		storage.resize(bytes.size() + gapSize);
		std::copy_n(bytes.begin(), split, storage.begin());
		std::copy(bytes.begin() + split, bytes.end(), storage.begin() + split + gapSize);
		return {storage.data(), storage.data() + gapSize, split, bytes.size()};
	}
};

enum class Event { Begin, End, Insert, Delete };
struct Action {
	Event event;
	Sci::Position position;
	std::string bytes;
	bool operator==(const Action &other) const {
		return event == other.event && position == other.position && bytes == other.bytes;
	}
};

struct Document {
	CellBuffer cb;
	int behavior;
	bool readOnly;
	unsigned int edits = 0;
	std::vector<Action> trace;
    int fault=-1,eventCount=0;

	Sci::Position LengthNoExcept() const noexcept { return static_cast<Sci::Position>(cb.bytes.size()); }
	Sci::Position InsertString(Sci::Position position, const char *bytes, Sci::Position length) {
		trace.push_back({Event::Insert, position, std::string(bytes, length)});
		if(eventCount++==fault)throw std::runtime_error("edit failure");
        const auto edit = edits++;
		if (readOnly || ((behavior == 1 || behavior == 4) && edit % 5 == 0))
			return 0;
		const std::string replacement = behavior == 2 && edit % 3 == 0 ?
			std::string("+\r\n",3) : std::string(bytes, length);
		cb.bytes.insert(position, replacement);
		cb.gap = position + replacement.size();
		return static_cast<Sci::Position>(replacement.size());
	}
	bool DeleteChars(Sci::Position position, Sci::Position length) {
		trace.push_back({Event::Delete, position, cb.bytes.substr(position, length)});
		if(eventCount++==fault)throw std::runtime_error("edit failure");
        const auto edit = edits++;
		if (readOnly || (behavior == 3 && edit % 7 == 0))
			return false;
		cb.bytes.erase(position, length);
		cb.gap = position;
		return behavior != 4 || edit % 7 != 1;
	}
	void ConvertLineEnds(EndOfLine mode);
	void ConvertLineEndsPort(EndOfLine mode);
};

struct UndoGroup {
	Document &document;
	explicit UndoGroup(Document *document_) : document(*document_) {
		document.trace.push_back({Event::Begin, 0, {}});
	}
	~UndoGroup() { document.trace.push_back({Event::End, 0, {}}); }
};

#include "notex_document_eol_controller_helpers.inc"
#include "notex_reference_document_eol_controller.inc"
#include "notex_document_eol_controller_adapter.inc"

size_t comparisonCases=0;
bool Compare(std::string_view bytes, size_t gap, EndOfLine mode, int behavior, bool readOnly = false, int fault=-1) {
    ++comparisonCases;
	Document original{{std::string(bytes), gap, {}}, behavior, readOnly, 0, {}};
	Document migrated = original;
	original.fault=migrated.fault=fault;std::string firstError,secondError;try{original.ConvertLineEnds(mode);}catch(const std::exception &e){firstError=e.what();}
	try{migrated.ConvertLineEndsPort(mode);}catch(const std::exception &e){secondError=e.what();}
	return original.cb.bytes == migrated.cb.bytes && original.trace == migrated.trace && firstError==secondError;
}

bool CompareAll() {
    for(int mode=0;mode<5;++mode)for(int behavior=0;behavior<5;++behavior)for(int fault=0;fault<20;++fault)if(!Compare("\r\n\n\r\rtest\n",3,static_cast<EndOfLine>(mode),behavior,false,fault))return false;
	for (const auto &test : {std::pair{'\r', EndOfLine::Lf}, std::pair{'\n', EndOfLine::Cr}}) {
		Document unchanged{{std::string(1, test.first), 1, {}}, 0, true, 0, {}};
		unchanged.ConvertLineEndsPort(test.second);
		if (unchanged.cb.bytes != std::string(1, test.first) || unchanged.trace.size() != 4 ||
			unchanged.trace[0].event != Event::Begin || unchanged.trace[1].event != Event::Insert ||
			unchanged.trace[2].event != Event::Delete || unchanged.trace[3].event != Event::End)
			return false;
	}
	if (!Compare("\r\n\r\n\n", 3, EndOfLine::CrLf, 0, true))
		return false;
	if (!Compare(std::string(4131, 'x') + "\r\n\n\r" + std::string(4103, 'y'), 4132, EndOfLine::Cr, 0))
		return false;

	uint32_t random = 0xba897c41;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 7;
	};
	for (size_t sample = 0; sample < 384; ++sample) {
		std::string bytes;
		if (sample != 0) {
			bytes = "\r\n\r\r\n\n\r \xc2\x85\xe2\x80\xa8\xe2\x80\xa9";
			bytes += '\0';
			for (size_t i = 0; i < sample % 47; ++i) {
				const auto byte = next();
				bytes += byte % 5 == 0 ? '\r' : byte % 5 == 1 ? '\n' : static_cast<char>(byte);
			}
			bytes += "\n\r";
		}
		for (size_t gap = 0; gap < 4; ++gap) {
			const size_t split = gap == 0 ? 0 : gap == 1 ? bytes.size() : next() % (bytes.size() + 1);
			for (int behavior = 0; behavior < 5; ++behavior) {
				for (const int mode : {0,1,2,4}) {
					if (!Compare(bytes, split, static_cast<EndOfLine>(mode), behavior)) {
						std::fprintf(stderr, "Convert EOLs differs sample=%zu gap=%zu behavior=%d mode=%d\n",
							sample, gap, behavior, mode);
						return false;
					}
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_document_eol_controller_reference() {
	const bool pass=NotexDocumentEolControllerFixture::CompareAll();std::printf("Document EOL controller original differential: %zu cases\n",NotexDocumentEolControllerFixture::comparisonCases);return pass;
}



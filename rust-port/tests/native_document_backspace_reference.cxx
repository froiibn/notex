// Compare original BackSpace and DelCharBack range, indent and callback policy.
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

#include "Position.h"

namespace NotexDocumentBackspaceReference {
enum class Effect { Line, LineStart, Column, Indentation, Size, Crlf, Character, Delete, SetIndentation };
struct Visit {
	Effect effect;
	Sci::Position first;
	Sci::Position second;
	bool operator==(const Visit &other) const noexcept {
		return effect == other.effect && first == other.first && second == other.second;
	}
};

struct Document {
	int dbcsCodePage = 0;
	int tabSize = 4;
	bool backspaceUnindents = true;
	std::string bytes;
	std::vector<Sci::Position> starts;
	std::vector<Sci::Position> characters;
	mutable std::vector<Visit> visits;
	size_t fail = 0;

	void DelCharBack(Sci::Position pos);
	void DelCharBackPort(Sci::Position pos);
	Sci::Position BackSpace(Sci::Position pos, bool allowLineStartDeletion);
	Sci::Position BackSpacePort(Sci::Position pos, bool allowLineStartDeletion);
	void Log(Effect effect, Sci::Position first = 0, Sci::Position second = 0) const {
		visits.push_back({effect, first, second});
		if (visits.size() == fail)
			throw std::runtime_error("fixture failure");
	}
	Sci::Line RawLine(Sci::Position pos) const {
		return std::max<ptrdiff_t>(0, std::upper_bound(starts.begin(), starts.end(), pos) - starts.begin() - 1);
	}
	Sci::Line SciLineFromPosition(Sci::Position pos) const {
		Log(Effect::Line, pos);
		return RawLine(pos);
	}
	Sci::Position LineStart(Sci::Line line) const {
		Log(Effect::LineStart, line);
		return starts[line];
	}
	Sci::Position GetColumn(Sci::Position pos) const {
		Log(Effect::Column, pos);
		Sci::Position column = 0;
		for (auto at = starts[RawLine(pos)]; at < std::min(pos, static_cast<Sci::Position>(bytes.size())); ++at)
			column = bytes[at] == '\t' ? (column / tabSize + 1) * tabSize : column + 1;
		return column;
	}
	int GetLineIndentation(Sci::Line line) {
		Log(Effect::Indentation, line);
		int columns = 0;
		for (size_t at = starts[line]; at < bytes.size(); ++at) {
			if (bytes[at] == '\t')
				columns = (columns / tabSize + 1) * tabSize;
			else if (bytes[at] == ' ')
				++columns;
			else
				break;
		}
		return columns;
	}
	int IndentSize() const {
		Log(Effect::Size);
		return tabSize;
	}
	bool IsCrLf(Sci::Position pos) const {
		Log(Effect::Crlf, pos);
		return pos >= 0 && static_cast<size_t>(pos + 1) < bytes.size() &&
			bytes[pos] == '\r' && bytes[pos + 1] == '\n';
	}
	Sci::Position NextPosition(Sci::Position pos, int direction) const {
		Log(Effect::Character, pos, direction);
		const auto before = std::lower_bound(characters.begin(), characters.end(), pos);
		return before == characters.begin() ? 0 : *(before - 1);
	}
	void DeleteChars(Sci::Position pos, Sci::Position length) { Log(Effect::Delete, pos, length); }
	Sci::Position SetLineIndentation(Sci::Line line, Sci::Position columns) {
		Log(Effect::SetIndentation, line, columns);
		return starts[line] + columns;
	}
};

#include "notex_reference_document_backspace.inc"
#include "notex_document_backspace_bridge.inc"

bool CompareAll() {
	uint32_t random = 0x9817f341;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	size_t total = 0;
	for (size_t sample = 0; sample < 512; ++sample) {
		Document reference;
		reference.dbcsCodePage = sample % 3 == 0 ? 0 : (sample % 3 == 1 ? 932 : 65001);
		reference.tabSize = 1 + sample % 16;
		const auto append = [&](const std::string &unit) {
			reference.characters.push_back(reference.bytes.size());
			reference.bytes += unit;
		};
		for (size_t line = 0; line <= sample % 18; ++line) {
			reference.starts.push_back(reference.bytes.size());
			for (size_t unit = 0, count = next() % 11; unit < count; ++unit)
				append(next() % 3 == 0 ? "\t" : " ");
			for (size_t unit = 0, count = next() % 12; unit < count; ++unit) {
				switch (next() % 4) {
				case 0: append("a"); break;
				case 1: append("\x82\xa0"); break;
				case 2: append("\xf0\x9f\x99\x82"); break;
				case 3: append("\xff"); break;
				}
			}
			if (line != sample % 18)
				append(line % 3 == 0 ? "\r\n" : (line % 3 == 1 ? "\n" : "\r"));
		}
		reference.characters.push_back(reference.bytes.size());
		Document migrated = reference;
		for (size_t query = 0; query < 128; ++query) {
			const auto pos = query % 4 == 0 ? reference.starts[next() % reference.starts.size()] :
				static_cast<Sci::Position>(next() % (reference.bytes.size() + 9)) - 4;
			reference.backspaceUnindents = migrated.backspaceUnindents = (query % 4 < 2);
			reference.visits.clear();
			migrated.visits.clear();
			reference.fail = migrated.fail = query % 11 == 0 ? next() % 8 : 0;
			const bool allowStart = query % 3 == 0;
			Sci::Position oldResult = -2;
			Sci::Position portResult = -2;
			if (query % 5 == 0) {
				bool oldFailure = false;
				bool portFailure = false;
				try { reference.DelCharBack(pos); }
				catch (const std::runtime_error &) { oldFailure = true; }
				try { migrated.DelCharBackPort(pos); }
				catch (const std::runtime_error &) { portFailure = true; }
				oldResult = oldFailure;
				portResult = portFailure;
			} else {
				try { oldResult = reference.BackSpace(pos, allowStart); }
				catch (const std::runtime_error &) {}
				try { portResult = migrated.BackSpacePort(pos, allowStart); }
				catch (const std::runtime_error &) {}
			}
			if (oldResult != portResult || reference.visits != migrated.visits) {
				std::fprintf(stderr, "Backspace differs sample=%zu query=%zu\n", sample, query);
				return false;
			}
			++total;
		}
	}
	std::printf("PASS: %zu original backspace decisions, native callback orders and exceptions\n", total);
	return true;
}
}

extern "C" bool notex_compare_document_backspace_reference() {
	return NotexDocumentBackspaceReference::CompareAll();
}

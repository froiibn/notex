// Native Selection ABI for Rust byte and virtual-space arithmetic.
// Copyright 2009 by Neil Hodgson. See ../../scintilla/License.txt.

#include <cstddef>
#include <cstring>
#include <exception>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <type_traits>
#include <vector>

#include "Debugging.h"
#include "Position.h"
#include "Selection.h"
#include "scintilla_ffi_exceptions.h"

namespace Scintilla::Internal {
namespace {

struct PositionPair {
	Sci::Position position;
	Sci::Position virtualSpace;
};

struct RangePair {
	PositionPair caret;
	PositionPair anchor;
};

struct SegmentPair {
	PositionPair start;
	PositionPair end;
};

struct SelectionQuery {
	PositionPair start;
	PositionPair end;
	Sci::Position value;
};

struct ParsedRange {
	RangePair range;
	size_t consumed;
	int error;
};
struct SelectionMeta {
	RangePair rectangle;
	size_t main;
	int kind;
	int error;
	size_t count;
};

static_assert(std::is_standard_layout_v<SelectionPosition> && std::is_trivially_copyable_v<SelectionPosition>);
static_assert(sizeof(SelectionPosition) == sizeof(PositionPair) && alignof(SelectionPosition) == alignof(PositionPair));
static_assert(std::is_standard_layout_v<SelectionRange> && std::is_trivially_copyable_v<SelectionRange>);
static_assert(sizeof(SelectionRange) == sizeof(RangePair) && alignof(SelectionRange) == alignof(RangePair));

extern "C" {
size_t notex_selection_index(size_t, size_t, bool) noexcept;
bool notex_selection_is_rectangular(int) noexcept;
PositionPair notex_selection_start(RangePair, RangePair, int) noexcept;
bool notex_selection_position_compare(PositionPair, PositionPair, unsigned int) noexcept;
double notex_selection_virtual_width(PositionPair, double) noexcept;
Sci::Position notex_selection_range_length(RangePair) noexcept;
using SelectionAction = bool (*)(void *, unsigned int) noexcept;
void notex_selection_tentative(void *, bool, SelectionAction) noexcept;
ParsedRange notex_selection_parse_range(const char *, size_t, bool) noexcept;
void *notex_selection_parse(const char *, size_t) noexcept;
SelectionMeta notex_selection_parsed_meta(const void *) noexcept;
void notex_selection_parsed_copy(const void *, void *) noexcept;
void notex_selection_parsed_drop(void *) noexcept;
void *notex_selection_text(const void *, size_t, RangePair, size_t, int, unsigned int) noexcept;
const char *notex_selection_text_data(const void *, size_t *) noexcept;
void notex_selection_text_drop(void *) noexcept;
bool notex_selection_contains(RangePair, PositionPair, bool, bool) noexcept;
SelectionQuery notex_selection_query(const void *, size_t, unsigned int, size_t, Sci::Position) noexcept;
void notex_selection_move_all(void *, size_t, void *, bool, bool, Sci::Position, Sci::Position) noexcept;
size_t notex_selection_compact(void *, size_t, size_t *, unsigned int, size_t, RangePair, Sci::Position) noexcept;
size_t notex_selection_drop_main(size_t, size_t, size_t) noexcept;
void notex_selection_position_move(PositionPair *position, bool insert, Sci::Position start,
	Sci::Position length, bool moveEqual) noexcept;
void notex_selection_range_move(RangePair *range, bool insert, Sci::Position start, Sci::Position length) noexcept;
SegmentPair notex_selection_range_intersect(const RangePair *range, const SegmentPair *check) noexcept;
void notex_selection_range_set(RangePair *range, const PositionPair *point, bool start) noexcept;
bool notex_selection_range_trim(RangePair *range, const RangePair *other) noexcept;
void notex_selection_range_truncate(RangePair *range, Sci::Position limit) noexcept;
void notex_selection_range_minimize_virtual(RangePair *range) noexcept;
bool notex_selection_range_backspace_virtual(RangePair *range) noexcept;
}

PositionPair Raw(SelectionPosition position) noexcept {
	return {position.Position(), position.VirtualSpace()};
}

RangePair Raw(SelectionRange range) noexcept {
	return {Raw(range.caret), Raw(range.anchor)};
}

SelectionPosition Restore(PositionPair position) noexcept {
	// Session strings can retain a negative virtual-space field. The normal
	// position constructor would clamp it during a round trip across Rust.
	SelectionPosition restored;
	std::memcpy(static_cast<void *>(&restored), &position, sizeof restored);
	return restored;
}

SelectionRange Restore(const RangePair &range) noexcept {
	return {Restore(range.caret), Restore(range.anchor)};
}

void ParseFailure(int error) {
	if (error == 1) throw std::runtime_error("from_chars out of range.");
	if (error != 0) throw std::runtime_error("from_chars failed.");
}

struct ParsedOwner {
	void *value;
	~ParsedOwner() { notex_selection_parsed_drop(value); }
};
std::string SelectionText(const void *ranges, size_t count, RangePair rectangle, size_t main, int kind, unsigned int op) {
	struct Owner {
		void *value;
		~Owner() { notex_selection_text_drop(value); }
	} owner{notex_selection_text(ranges, count, rectangle, main, kind, op)};
	size_t length = 0;
	const char *text = notex_selection_text_data(owner.value, &length);
	return std::string(text, length);
}

}

SelectionPosition::SelectionPosition(std::string_view &sv) : position(0) {
	const auto parsed = notex_selection_parse_range(sv.data(), sv.size(), true);
	sv.remove_prefix(parsed.consumed);
	ParseFailure(parsed.error);
	position = parsed.range.caret.position;
	virtualSpace = parsed.range.caret.virtualSpace;
}
SelectionRange::SelectionRange(std::string_view &sv) {
	const auto parsed = notex_selection_parse_range(sv.data(), sv.size(), false);
	sv.remove_prefix(parsed.consumed);
	ParseFailure(parsed.error);
	*this = Restore(parsed.range);
}
Selection::Selection(std::string_view sv) : mainRange(0), moveExtends(false), tentativeMain(false), selType(SelTypes::stream) {
	ParsedOwner owner{notex_selection_parse(sv.data(), sv.size())};
	const auto meta = notex_selection_parsed_meta(owner.value);
	if (meta.error == 3) throw std::bad_alloc();
	ranges.resize(meta.count);
	notex_selection_parsed_copy(owner.value, ranges.data());
	rangeRectangular = Restore(meta.rectangle);
	mainRange = meta.main;
	selType = static_cast<SelTypes>(meta.kind);
}
std::string SelectionPosition::ToString() const {
	return SelectionText(nullptr, 0, {Raw(*this), Raw(*this)}, 0, 0, 0);
}
std::string SelectionRange::ToString() const {
	return SelectionText(nullptr, 0, Raw(*this), 0, 0, 1);
}
std::string Selection::ToString() const {
	return SelectionText(ranges.data(), ranges.size(), Raw(rangeRectangular), mainRange, static_cast<int>(selType), 2);
}

void SelectionPosition::MoveForInsertDelete(bool insertion, Sci::Position startChange,
	Sci::Position length, bool moveForEqual) noexcept {
	PositionPair raw{position, virtualSpace};
	notex_selection_position_move(&raw, insertion, startChange, length, moveForEqual);
	position = raw.position;
	virtualSpace = raw.virtualSpace;
}

void SelectionRange::MoveForInsertDelete(bool insertion, Sci::Position startChange, Sci::Position length) noexcept {
	auto raw = Raw(*this);
	notex_selection_range_move(&raw, insertion, startChange, length);
	*this = Restore(raw);
}

SelectionSegment SelectionRange::Intersect(SelectionSegment check) const noexcept {
	const auto raw = Raw(*this);
	const SegmentPair rawCheck{Raw(check.start), Raw(check.end)};
	const auto result = notex_selection_range_intersect(&raw, &rawCheck);
	return {Restore(result.start), Restore(result.end)};
}

void SelectionRange::StartSet(SelectionPosition point) noexcept {
	auto raw = Raw(*this);
	const auto rawPoint = Raw(point);
	notex_selection_range_set(&raw, &rawPoint, true);
	*this = Restore(raw);
}

void SelectionRange::EndSet(SelectionPosition point) noexcept {
	auto raw = Raw(*this);
	const auto rawPoint = Raw(point);
	notex_selection_range_set(&raw, &rawPoint, false);
	*this = Restore(raw);
}

bool SelectionRange::Trim(SelectionRange other) noexcept {
	auto raw = Raw(*this);
	const auto rawOther = Raw(other);
	const bool empty = notex_selection_range_trim(&raw, &rawOther);
	*this = Restore(raw);
	return empty;
}

void SelectionRange::Truncate(Sci::Position length) noexcept {
	auto raw = Raw(*this);
	notex_selection_range_truncate(&raw, length);
	*this = Restore(raw);
}

void SelectionRange::MinimizeVirtualSpace() noexcept {
	auto raw = Raw(*this);
	notex_selection_range_minimize_virtual(&raw);
	*this = Restore(raw);
}

bool SelectionRange::BackSpaceVirtual() noexcept {
	auto raw = Raw(*this);
	const bool changed = notex_selection_range_backspace_virtual(&raw);
	*this = Restore(raw);
	return changed;
}

bool SelectionRange::Contains(Sci::Position pos) const noexcept {
	return notex_selection_contains(Raw(*this), {pos, 0}, true, false);
}
bool SelectionRange::Contains(SelectionPosition point) const noexcept {
	return notex_selection_contains(Raw(*this), Raw(point), false, false);
}
bool SelectionRange::ContainsCharacter(Sci::Position pos) const noexcept {
	return notex_selection_contains(Raw(*this), {pos, 0}, true, true);
}
bool SelectionRange::ContainsCharacter(SelectionPosition point) const noexcept {
	return notex_selection_contains(Raw(*this), Raw(point), false, true);
}
SelectionSegment Selection::Limits() const noexcept {
	const auto result = notex_selection_query(ranges.data(), ranges.size(), 0, mainRange, 0);
	return {Restore(result.start), Restore(result.end)};
}
bool Selection::Empty() const noexcept {
	return notex_selection_query(ranges.data(), ranges.size(), 1, mainRange, 0).value != 0;
}
SelectionPosition Selection::Last() const noexcept {
	return Restore(notex_selection_query(ranges.data(), ranges.size(), 2, mainRange, 0).start);
}
Sci::Position Selection::Length() const noexcept {
	return notex_selection_query(ranges.data(), ranges.size(), 3, mainRange, 0).value;
}
InSelection Selection::CharacterInSelection(Sci::Position pos) const noexcept {
	return static_cast<InSelection>(notex_selection_query(ranges.data(), ranges.size(), 4, mainRange, pos).value);
}
InSelection Selection::InSelectionForEOL(Sci::Position pos) const noexcept {
	return static_cast<InSelection>(notex_selection_query(ranges.data(), ranges.size(), 5, mainRange, pos).value);
}
Sci::Position Selection::VirtualSpaceFor(Sci::Position pos) const noexcept {
	return notex_selection_query(ranges.data(), ranges.size(), 6, mainRange, pos).value;
}
void Selection::MovePositions(bool insertion, Sci::Position start, Sci::Position length) noexcept {
	notex_selection_move_all(ranges.data(), ranges.size(), &rangeRectangular,
		selType == SelTypes::rectangle, insertion, start, length);
}
void Selection::TrimSelection(SelectionRange range) noexcept {
	ranges.resize(notex_selection_compact(ranges.data(), ranges.size(), &mainRange, 0, 0, Raw(range), 0));
}
void Selection::TrimOtherSelections(size_t except, SelectionRange range) noexcept {
	notex_selection_compact(ranges.data(), ranges.size(), &mainRange, 1, except, Raw(range), 0);
}
void Selection::RemoveDuplicates() noexcept {
	ranges.resize(notex_selection_compact(ranges.data(), ranges.size(), &mainRange, 2, 0, {}, 0));
}
void Selection::Truncate(Sci::Position length) noexcept {
	ranges.resize(notex_selection_compact(ranges.data(), ranges.size(), &mainRange, 3, 0, {}, length));
	rangeRectangular.Truncate(length);
}
void Selection::DropSelection(size_t remove) noexcept {
	const auto mainNew = notex_selection_drop_main(ranges.size(), mainRange, remove);
	if (ranges.size() > 1 && remove < ranges.size()) {
		ranges.erase(ranges.begin() + remove);
		mainRange = mainNew;
	}
}

bool SelectionPosition::operator >(const SelectionPosition &other) const noexcept {
	return notex_selection_position_compare(Raw(*this), Raw(other), 0);
}
bool SelectionPosition::operator <=(const SelectionPosition &other) const noexcept {
	return notex_selection_position_compare(Raw(*this), Raw(other), 1);
}
bool SelectionPosition::operator >=(const SelectionPosition &other) const noexcept {
	return notex_selection_position_compare(Raw(*this), Raw(other), 2);
}
double SelectionPosition::VirtualSpaceWidth(double width) const noexcept {
	return notex_selection_virtual_width(Raw(*this), width);
}
Sci::Position SelectionRange::Length() const noexcept { return notex_selection_range_length(Raw(*this)); }
bool Selection::IsRectangular() const noexcept { return notex_selection_is_rectangular(static_cast<int>(selType)); }
SelectionSegment Selection::LimitsForRectangularElseMain() const noexcept {
	const auto query = notex_selection_query(ranges.data(), ranges.size(), 7, mainRange, static_cast<int>(selType));
	return {Restore(query.start), Restore(query.end)};
}
SelectionPosition Selection::Start() const noexcept {
	const auto main = IsRectangular() ? RangePair{} : Raw(ranges[mainRange]);
	return Restore(notex_selection_start(Raw(rangeRectangular), main, static_cast<int>(selType)));
}
void Selection::SetSelection(SelectionRange range) noexcept {
	ranges.resize(notex_selection_compact(ranges.data(), ranges.size(), &mainRange, 4, 0, Raw(range), 0));
}
void Selection::AddSelection(SelectionRange range) {
	TrimSelection(range);
	ranges.push_back(range);
	mainRange = notex_selection_index(ranges.size(), mainRange, false);
}
void Selection::AddSelectionWithoutTrim(SelectionRange range) {
	ranges.push_back(range);
	mainRange = notex_selection_index(ranges.size(), mainRange, false);
}
void Selection::RotateMain() noexcept {
	mainRange = notex_selection_index(ranges.size(), mainRange, true);
}
InSelection Selection::RangeType(size_t range) const noexcept {
	return static_cast<InSelection>(notex_selection_query(nullptr, 0, 8, mainRange, static_cast<Sci::Position>(range)).value);
}
void Selection::Clear() noexcept {
	ranges.resize(notex_selection_compact(ranges.data(), ranges.size(), &mainRange, 5, 0, {}, 0));
	rangesSaved.clear();
	rangeRectangular.Reset();
	moveExtends = false;
	tentativeMain = false;
	selType = SelTypes::stream;
}
void Selection::TentativeSelection(SelectionRange range) {
	struct Context { Selection &selection; SelectionRange range; std::exception_ptr error; } context{*this, range, {}};
	const auto action = +[](void *opaque, unsigned int op) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		auto &selection = context.selection;
		return GuardEngineCallback(context.error, false, [&]() {
			switch (op) {
			case 0: selection.rangesSaved = selection.ranges; break;
			case 1: selection.ranges = selection.rangesSaved; break;
			case 2: selection.TrimSelection(context.range); break;
			case 3: selection.ranges.push_back(context.range); break;
			case 4: selection.mainRange = notex_selection_index(selection.ranges.size(), selection.mainRange, false); break;
			case 5: selection.TrimSelection(selection.ranges[selection.mainRange]); break;
			case 6: selection.tentativeMain = true; break;
			default: return false;
			}
			return true;
		});
	};
	notex_selection_tentative(&context, tentativeMain, action);
	if (context.error) std::rethrow_exception(context.error);
}

}

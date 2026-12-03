// Native annotation allocation and pointer lifetime for Rust packed records.
// Copyright 1998-2009 by Neil Hodgson. See ../../scintilla/License.txt.

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <forward_list>
#include <limits>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string_view>
#include <utility>
#include <vector>

#include "ScintillaTypes.h"
#include "Debugging.h"
#include "Position.h"
#include "SplitVector.h"
#include "Partitioning.h"
#include "CellBuffer.h"
#include "PerLine.h"

namespace Scintilla::Internal {
namespace {

constexpr int16_t individualStyles = 0x100;

struct Header {
	int16_t style;
	int16_t rows;
	int length;
};

static_assert(sizeof(Header) == 8 && offsetof(Header, length) == 4);

struct Layout {
	Header header;
	size_t size;
};

extern "C" {
bool notex_annotation_layout(size_t length, size_t rows, int16_t style, Layout *result) noexcept;
bool notex_annotation_text_layout(const char *text, size_t length, int16_t style, Layout *result) noexcept;
void notex_annotation_write_record(char *record, const Layout *layout, const char *text,
	const unsigned char *styles) noexcept;
void notex_annotation_write_styles(char *record, size_t length, const unsigned char *styles) noexcept;
}

Header ReadHeader(const char *record) noexcept {
	Header header{};
	if (record)
		std::memcpy(&header, record, sizeof header);
	return header;
}

std::unique_ptr<char[]> BuildRecord(const Layout &layout, const char *text, const unsigned char *styles) {
	std::unique_ptr<char[]> record(new char[layout.size]);
	notex_annotation_write_record(record.get(), &layout, text, styles);
	return record;
}

std::unique_ptr<char[]> ResizeRecord(const char *old, int16_t style, const unsigned char *styles) {
	const Header header = ReadHeader(old);
	Layout layout{};
	if (!notex_annotation_layout(header.length, header.rows, style, &layout))
		throw std::length_error("annotation record capacity");
	return BuildRecord(layout, old ? old + sizeof(Header) : nullptr, styles);
}

Sci::Line LineCountFor(Sci::Line line) {
	if (line == std::numeric_limits<Sci::Line>::max())
		throw std::length_error("annotation line capacity");
	return line + 1;
}

}

void LineAnnotation::SetText(Sci::Line line, const char *text) {
	if (line < 0)
		return;
	if (!text) {
		if (line < annotations.Length())
			annotations[line].reset();
		return;
	}
	Layout layout{};
	if (!notex_annotation_text_layout(text, std::strlen(text), static_cast<int16_t>(Style(line)), &layout))
		throw std::length_error("annotation text capacity");
	const Sci::Line count = LineCountFor(line);
	auto record = BuildRecord(layout, text, nullptr);
	annotations.EnsureLength(count);
	annotations[line] = std::move(record);
}

void LineAnnotation::SetStyle(Sci::Line line, int style) {
	if (line < 0)
		return;
	annotations.EnsureLength(LineCountFor(line));
	auto &record = annotations[line];
	const int16_t storedStyle = static_cast<int16_t>(style);
	if (!record || (storedStyle == individualStyles && ReadHeader(record.get()).style != individualStyles)) {
		record = ResizeRecord(record.get(), storedStyle, nullptr);
	} else {
		std::memcpy(record.get(), &storedStyle, sizeof storedStyle);
	}
}

void LineAnnotation::SetStyles(Sci::Line line, const unsigned char *styles) {
	if (line < 0)
		return;
	annotations.EnsureLength(LineCountFor(line));
	auto &record = annotations[line];
	const Header header = ReadHeader(record.get());
	if (!record || header.style != individualStyles) {
		record = ResizeRecord(record.get(), individualStyles, styles);
	} else {
		notex_annotation_write_styles(record.get(), header.length, styles);
	}
}

}

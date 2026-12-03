// Scintilla vector allocation and ABI for Rust undo position packing.
// Copyright 1998-2024 by Neil Hodgson. See ../../scintilla/License.txt.

#include <cassert>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

#include "Position.h"

namespace Scintilla::Internal {
enum class ActionType : unsigned char;
struct Action;
}

#include "UndoHistory.h"

namespace Scintilla::Internal {

extern "C" {
SizeMax notex_scaled_vector_width(size_t value) noexcept;
size_t notex_scaled_vector_read(const uint8_t *bytes, size_t width) noexcept;
void notex_scaled_vector_write(uint8_t *bytes, size_t width, size_t value) noexcept;
void notex_scaled_vector_widen(uint8_t *bytes, size_t count, size_t oldWidth, size_t newWidth) noexcept;
}

size_t ScaledVector::Size() const noexcept {
	return bytes.size() / element.size;
}

size_t ScaledVector::ValueAt(size_t index) const noexcept {
	return notex_scaled_vector_read(bytes.data() + index * element.size, element.size);
}

intptr_t ScaledVector::SignedValueAt(size_t index) const noexcept {
	return static_cast<intptr_t>(ValueAt(index));
}

void ScaledVector::SetValueAt(size_t index, size_t value) {
	if (value > element.maxValue) {
		const SizeMax wider = notex_scaled_vector_width(value);
		const size_t count = Size();
		if (count > bytes.max_size() / wider.size)
			throw std::length_error("scaled vector capacity");
		bytes.resize(count * wider.size);
		notex_scaled_vector_widen(bytes.data(), count, element.size, wider.size);
		element = wider;
	}
	notex_scaled_vector_write(bytes.data() + index * element.size, element.size, value);
}

void ScaledVector::ClearValueAt(size_t index) noexcept {
	notex_scaled_vector_write(bytes.data() + index * element.size, element.size, 0);
}

void ScaledVector::Clear() noexcept {
	bytes.clear();
}

void ScaledVector::Truncate(size_t length) noexcept {
	assert(length <= Size());
	bytes.resize(length * element.size);
}

void ScaledVector::ReSize(size_t length) {
	if (length > bytes.max_size() / element.size)
		throw std::length_error("scaled vector capacity");
	bytes.resize(length * element.size);
}

void ScaledVector::PushBack() {
	ReSize(Size() + 1);
}

size_t ScaledVector::SizeInBytes() const noexcept {
	return bytes.size();
}

}

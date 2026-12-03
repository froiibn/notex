// Compare cache hit, eviction, and measurement behavior against the original.

#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <functional>
#include <limits>
#include <memory>
#include <mutex>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

#include "../engine/scintilla_position_cache_ffi.h"

namespace NotexPositionCacheReference {

namespace Scintilla::Internal {

using XYPOSITION = double;
constexpr size_t positionCacheDefaultSize = 0x400;

struct Font {
	unsigned int style;
};

struct Style {
	bool monospaceASCII = false;
	double monospaceCharacterWidth = 0;
	std::unique_ptr<Font> font;
};

struct ViewStyle {
	std::vector<Style> styles;
};

struct Surface {
	unsigned int calls = 0;
	bool throwNext = false;

	void Measure(const Font *font, std::string_view text, double *positions, bool unicode) {
		++calls;
		if (throwNext) {
			throwNext = false;
			throw std::runtime_error("injected font measurement failure");
		}
		double x = static_cast<double>(calls % 127) / 16;
		for (size_t i = 0; i < text.size(); ++i) {
			x += 1 + static_cast<unsigned char>(text[i]) % 9 + font->style + (unicode ? 0.25 : 0);
			positions[i] = x;
		}
	}

	void MeasureWidths(const Font *font, std::string_view text, double *positions) {
		Measure(font, text, positions, false);
	}
	void MeasureWidthsUTF8(const Font *font, std::string_view text, double *positions) {
		Measure(font, text, positions, true);
	}
};

class IPositionCache {
public:
	virtual ~IPositionCache() = default;
	virtual void Clear() noexcept = 0;
	virtual void SetSize(size_t size) = 0;
	virtual size_t GetSize() const noexcept = 0;
	virtual void MeasureWidths(Surface *, const ViewStyle &, unsigned int, bool,
		std::string_view, double *, bool) = 0;
};

std::unique_ptr<IPositionCache> CreatePositionCache();

}

using namespace Scintilla::Internal;

#include "notex_reference_position_cache.inc"

}

namespace {

namespace Reference = NotexPositionCacheReference::Scintilla::Internal;

struct Context {
	Reference::Surface *surface;
	const Reference::Font *font;
	std::exception_ptr failure;
};

constexpr PositionCacheOperations operations{
	[](const char *text, size_t length, unsigned int style, bool unicode) noexcept {
		return std::hash<std::string_view>{}({text, length}) ^
			(std::hash<unsigned int>{}(style) << 1) ^ static_cast<size_t>(unicode);
	},
	[](void *state, const PositionCacheRequest *request) noexcept {
		auto &context = *static_cast<Context *>(state);
		try {
			context.surface->Measure(context.font, {request->text, request->length},
				request->positions, request->unicode);
			return true;
		} catch (...) {
			context.failure = std::current_exception();
			return false;
		}
	},
};

bool Compare() {
	Reference::ViewStyle view;
	for (unsigned int i = 0; i < 5; ++i) {
		const bool monospace = i == 1 || i == 3;
		view.styles.push_back({monospace, 7.25 + i, std::make_unique<Reference::Font>(Reference::Font{i})});
	}
	Reference::Surface before;
	Reference::Surface after;
	const auto reference = Reference::CreatePositionCache();
	const std::unique_ptr<NotexPositionCache, decltype(&notex_position_cache_destroy)> port{
		notex_position_cache_create(Reference::positionCacheDefaultSize), notex_position_cache_destroy};
	if (reference->GetSize() != notex_position_cache_size(port.get()))
		return false;
	const auto impossibleSize = std::numeric_limits<size_t>::max();
	bool impossibleSizeRejected = false;
	try {
		reference->SetSize(impossibleSize);
	} catch (const std::length_error &) {
		impossibleSizeRejected = true;
	}
	if (!impossibleSizeRejected || notex_position_cache_resize(port.get(), impossibleSize) != 1 ||
		reference->GetSize() != notex_position_cache_size(port.get()))
		return false;
	const auto resize = [&](size_t size) {
		reference->SetSize(size);
		return notex_position_cache_resize(port.get(), size) == 0 && reference->GetSize() == size &&
			notex_position_cache_size(port.get()) == size;
	};
	const auto compare = [&](std::string_view text, unsigned int id, bool utf8, bool lock) {
		std::vector<double> original(text.size(), -1);
		std::vector<double> rust(text.size(), -1);
		const auto &style = view.styles[id];
		const PositionCacheRequest request{text.data(), text.size(), rust.data(), id, utf8,
			style.monospaceASCII, style.monospaceCharacterWidth};
		Context context{&after, style.font.get(), {}};
		bool referenceThrew = false;
		bool portThrew = false;
		try {
			reference->MeasureWidths(&before, view, id, utf8, text, original.data(), lock);
		} catch (const std::runtime_error &) {
			referenceThrew = true;
		}
		try {
			notex_position_cache_measure(port.get(), &request, &context, &operations);
			if (context.failure)
				std::rethrow_exception(context.failure);
		} catch (const std::runtime_error &) {
			portThrew = true;
		}
		if (referenceThrew == portThrew && before.calls == after.calls && original == rust)
			return true;
		std::fprintf(stderr, "Position cache comparison, length %zu, style %u, measure %u/%u, threw %d/%d\n",
			text.size(), id, before.calls, after.calls, referenceThrew, portThrew);
		return false;
	};
	const std::string entries[] = {"a", "notex", "very short", "a\t", "\xce\xbb", std::string("a\0b", 3),
		std::string(39, 'a'), std::string(40, 'b'), std::string(81, 'c'), "\xff\xfe\xce"};
	uint32_t random = 0x9ea32f76;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (size_t size : {0, 1, 7, 8, 64, 1024}) {
		if (!resize(size))
			return false;
		for (int sample = 0; sample < 1500; ++sample) {
			if (sample % 150 == 0) {
				reference->Clear();
				notex_position_cache_clear(port.get());
				before.throwNext = after.throwNext = true;
				if (!compare("throw", 0, true, true) || !compare("throw", 0, true, true))
					return false;
			}
			if (!compare(entries[next() % (sizeof(entries) / sizeof(entries[0]))], next() % 5,
				next() % 2 != 0, sample % 2 != 0)) {
				std::fprintf(stderr, "Position cache size %zu, sample %d\n", size, sample);
				return false;
			}
		}
	}
	if (!resize(19))
		return false;
	for (int index = 0; index < 62'000; ++index) {
		const std::string text = "segment" + std::to_string(index);
		if (!compare(text, 0, false, true) || !compare(text, 0, false, true) ||
			!compare(entries[index % (sizeof(entries) / sizeof(entries[0]))], 2, true, false)) {
			std::fprintf(stderr, "Position cache clock rollover sample %d\n", index);
			return false;
		}
	}
	return true;
}

}

extern "C" bool notex_compare_position_cache_reference() noexcept {
	try {
		return Compare();
	} catch (const std::exception &error) {
		std::fprintf(stderr, "Position cache fixture: %s\n", error.what());
	} catch (...) {
		std::fprintf(stderr, "Position cache fixture threw an unknown exception\n");
	}
	return false;
}

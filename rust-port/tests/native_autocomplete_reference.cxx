// Compare the Rust completion policy through the native AutoComplete ABI.

#include <cstdint>
#include <cstdio>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Platform.h"
#include "Position.h"
#include "AutoComplete.h"
#undef SCINTILLATYPES_H
#undef GEOMETRY_H
#undef PLATFORM_H
#undef AUTOCOMPLETE_H
#undef PLAT_WIN
#undef PLAT_GTK
#undef PLAT_MACOSX
#undef PLAT_QT
#undef PLAT_CURSES
#define Scintilla NotexReferenceScintilla
#include "ScintillaTypes.h"
#include "../../scintilla/src/Geometry.h"
#include "Platform.h"
#include "AutoComplete.h"
#undef Scintilla

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexReferenceScintilla::Internal;

struct PortTypes {
	using ListBox = Port::ListBox;
	using Window = Port::Window;
	using Point = Port::Point;
	using Rectangle = Port::PRectangle;
	using Font = Port::Font;
	using Delegate = Port::IListBoxDelegate;
	using Options = Port::ListOptions;
	using Technology = Scintilla::Technology;
};

struct OriginalTypes {
	using ListBox = Original::ListBox;
	using Window = Original::Window;
	using Point = Original::Point;
	using Rectangle = Original::PRectangle;
	using Font = Original::Font;
	using Delegate = Original::IListBoxDelegate;
	using Options = Original::ListOptions;
	using Technology = NotexReferenceScintilla::Technology;
};

template<typename Types>
class RecordingList final : public Types::ListBox {
	std::vector<std::string> values;
	int selected = -1;

public:
	std::string rendered;
	bool throwOnSet = false;
	bool throwOnGet = false;

	void SetFont(const typename Types::Font *) override {}
	void Create(typename Types::Window &, int, typename Types::Point, int, bool, typename Types::Technology) override {}
	void SetAverageCharWidth(int) override {}
	void SetVisibleRows(int) override {}
	int GetVisibleRows() const override { return 0; }
	typename Types::Rectangle GetDesiredRect() override { return typename Types::Rectangle(); }
	int CaretFromEdge() override { return 0; }
	void Clear() noexcept override { values.clear(); selected = -1; }
	void Append(char *, int) override {}
	int Length() override { return static_cast<int>(values.size()); }
	void Select(int item) override { selected = item; }
	int GetSelection() override { return selected; }
	int Find(const char *) override { return -1; }
	std::string GetValue(int item) override {
		if (throwOnGet)
			throw std::runtime_error("injected completion selection failure");
		return values.at(item);
	}
	void RegisterImage(int, const char *) override {}
	void RegisterRGBAImage(int, int, int, const unsigned char *) override {}
	void ClearRegisteredImages() override {}
	void SetDelegate(typename Types::Delegate *) override {}
	void SetOptions(typename Types::Options) override {}

	void SetList(const char *text, char separator, char typeSeparator) override {
		if (throwOnSet)
			throw std::runtime_error("injected completion list failure");
		rendered = text;
		Clear();
		std::string_view rest(rendered);
		for (;;) {
			const size_t separatorAt = rest.find(separator);
			const auto item = rest.substr(0, separatorAt);
			values.emplace_back(item.substr(0, item.rfind(typeSeparator)));
			if (separatorAt == std::string_view::npos)
				break;
			rest.remove_prefix(separatorAt + 1);
		}
	}
};

}

namespace NotexReferenceScintilla::Internal {

ListBox::ListBox() noexcept = default;
ListBox::~ListBox() noexcept = default;
Window::~Window() noexcept = default;
void Window::Destroy() noexcept { wid = nullptr; }
void Window::Show(bool) {}

std::unique_ptr<ListBox> ListBox::Allocate() {
	return std::make_unique<RecordingList<OriginalTypes>>();
}

}

#ifdef NOTEX_AUTOCOMPLETE_STANDALONE
namespace Scintilla::Internal {

ListBox::ListBox() noexcept = default;
ListBox::~ListBox() noexcept = default;
Window::~Window() noexcept = default;
void Window::Destroy() noexcept { wid = nullptr; }
void Window::Show(bool) {}

std::unique_ptr<ListBox> ListBox::Allocate() {
	return std::make_unique<RecordingList<PortTypes>>();
}

}
#endif

namespace {

bool Compare() {
	Port::AutoComplete port;
	Original::AutoComplete original;
	port.lb = std::make_unique<RecordingList<PortTypes>>();
	auto &newList = *static_cast<RecordingList<PortTypes> *>(port.lb.get());
	auto &oldList = *static_cast<RecordingList<OriginalTypes> *>(original.lb.get());
	const auto callbackFailuresCaught = [](auto &completion, auto &list) {
		bool setCaught = false;
		list.throwOnSet = true;
		try {
			completion.SetList("a b c");
		} catch (const std::runtime_error &) {
			setCaught = true;
		}
		list.throwOnSet = false;
		completion.SetList("a b c");
		list.throwOnGet = true;
		bool getCaught = false;
		try {
			completion.Select("b");
		} catch (const std::runtime_error &) {
			getCaught = true;
		}
		list.throwOnGet = false;
		return setCaught && getCaught;
	};
	if (!callbackFailuresCaught(port, newList) || !callbackFailuresCaught(original, oldList))
		return false;
	port.autoHide = original.autoHide = false;
	port.SetStopChars(" #\x80\xff");
	original.SetStopChars(" #\x80\xff");
	port.SetFillUpChars(";/\xff");
	original.SetFillUpChars(";/\xff");
	for (int byte = 0; byte < 256; ++byte) {
		const char ch = static_cast<char>(byte);
		if (port.IsStopChar(ch) != original.IsStopChar(ch) ||
		    port.IsFillUpChar(ch) != original.IsFillUpChar(ch))
			return false;
	}
	uint32_t random = 0x2b6e4ea1;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	const char *words[] = {"", "Alpha", "alpha", "ALPHA", "alphabet", "AlpHa", "beta", "Bot", "b",
		"same", "SAME", "x\xff", "\xfe", "\xc2\xa3", "\xff" };
	const char *prefixes[] = {"", "a", "A", "Al", "alp", "Alpha", "alphabetical", "b", "BO", "B",
		"same", "SAME", "x", "\xc2", "\xff", "unknown" };
	for (int sample = 0; sample < 240; ++sample) {
		const char separator = sample % 2 ? '|' : ' ';
		const char type = sample % 5 ? '?' : ':';
		port.SetSeparator(separator);
		original.SetSeparator(separator);
		port.SetTypesep(type);
		original.SetTypesep(type);
		std::string source;
		const auto count = next() % 90;
		for (unsigned int item = 0; item < count; ++item) {
			if (item)
				source += separator;
			source += words[next() % (sizeof(words) / sizeof(words[0]))];
			if (next() % 3 == 0)
				source += type + std::to_string(item);
		}
		if (sample % 3 == 0)
			source += separator;
		for (int order = 0; order < 3; ++order) {
			port.autoSort = static_cast<Scintilla::Ordering>(order);
			original.autoSort = static_cast<NotexReferenceScintilla::Ordering>(order);
			for (bool ignore : {false, true}) {
				port.ignoreCase = original.ignoreCase = ignore;
				port.SetList(source.c_str());
				original.SetList(source.c_str());
				if (newList.rendered != oldList.rendered || newList.Length() != oldList.Length()) {
					std::fprintf(stderr, "Completion list sample %d, order %d, case %d\n", sample, order, ignore);
					return false;
				}
				for (int behaviour = 0; behaviour < 2; ++behaviour) {
					port.ignoreCaseBehaviour = static_cast<Scintilla::CaseInsensitiveBehaviour>(behaviour);
					original.ignoreCaseBehaviour = static_cast<NotexReferenceScintilla::CaseInsensitiveBehaviour>(behaviour);
					for (const char *prefix : prefixes) {
						port.Select(prefix);
						original.Select(prefix);
						if (port.GetSelection() != original.GetSelection()) {
							std::fprintf(stderr, "Completion select sample %d, order %d, case %d/%d: %s\n",
								sample, order, ignore, behaviour, prefix);
							return false;
						}
					}
				}
				for (int delta : {-1000, 0, 1, 1000}) {
					port.Move(delta);
					original.Move(delta);
					if (port.GetSelection() != original.GetSelection())
						return false;
				}
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_autocomplete_reference() noexcept {
	try {
		return Compare();
	} catch (...) {
		return false;
	}
}

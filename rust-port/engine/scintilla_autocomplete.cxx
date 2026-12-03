// Native ListBox and AutoComplete ABI for the Rust completion policy.
// Copyright 1998-2003 by Neil Hodgson. See ../../scintilla/License.txt.

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "ScintillaTypes.h"
#include "Debugging.h"
#include "Geometry.h"
#include "Platform.h"
#include "Position.h"
#include "AutoComplete.h"
#include "scintilla_ffi_exceptions.h"

using CompareItems = bool (*)(const void *, int, int) noexcept;

struct ListOperations {
	bool (*set)(void *, const char *) noexcept;
	bool (*length)(void *, int *) noexcept;
	int *(*resizeMatrix)(void *, size_t) noexcept;
	void (*sortMatrix)(void *, const void *, CompareItems) noexcept;
};

extern "C" {
void notex_autocomplete_list(const char *text, unsigned char separator, unsigned char typeSeparator,
	int ordering, bool ignoreCase, void *context, const ListOperations *ops) noexcept;
int notex_autocomplete_select(const char *word, const int *matrix, size_t count, int ordering,
	bool ignoreCase, bool respectCase, void *context, const char *(*get)(void *, int) noexcept) noexcept;
int notex_autocomplete_move(int current, int count, int delta) noexcept;
bool notex_autocomplete_contains(const char *chars, unsigned char byte) noexcept;
}

namespace Scintilla::Internal {

static_assert(static_cast<int>(Ordering::PreSorted) == 0 && static_cast<int>(Ordering::Custom) == 2);

AutoComplete::AutoComplete() :
	active(false),
	separator(' '),
	typesep('?'),
	ignoreCase(false),
	chooseSingle(false),
	options(AutoCompleteOption::Normal),
	imageScale(1.0),
	posStart(0),
	startLen(0),
	cancelAtStartPos(true),
	autoHide(true),
	dropRestOfWord(false),
	ignoreCaseBehaviour(CaseInsensitiveBehaviour::RespectCase),
	widthLBDefault(100),
	heightLBDefault(100),
	autoSort(Ordering::PreSorted) {
	lb = ListBox::Allocate();
}

AutoComplete::~AutoComplete() {
	if (lb)
		lb->Destroy();
}

bool AutoComplete::Active() const noexcept { return active; }

void AutoComplete::Start(Window &parent, int ctrlID,
	Sci::Position position, Point location, Sci::Position startLen_,
	int lineHeight, bool unicodeMode, Technology technology, ListOptions listOptions) {
	if (active)
		Cancel();
	lb->SetOptions(listOptions);
	lb->Create(parent, ctrlID, location, lineHeight, unicodeMode, technology);
	lb->Clear();
	active = true;
	startLen = startLen_;
	posStart = position;
}

void AutoComplete::SetStopChars(const char *chars) { stopChars = chars; }

bool AutoComplete::IsStopChar(char ch) const noexcept {
	return notex_autocomplete_contains(stopChars.c_str(), static_cast<unsigned char>(ch));
}

void AutoComplete::SetFillUpChars(const char *chars) { fillUpChars = chars; }

bool AutoComplete::IsFillUpChar(char ch) const noexcept {
	return notex_autocomplete_contains(fillUpChars.c_str(), static_cast<unsigned char>(ch));
}

void AutoComplete::SetSeparator(char value) noexcept { separator = value; }
char AutoComplete::GetSeparator() const noexcept { return separator; }
void AutoComplete::SetTypesep(char value) noexcept { typesep = value; }
char AutoComplete::GetTypesep() const noexcept { return typesep; }

void AutoComplete::SetList(const char *list) {
	struct Context {
		AutoComplete &completion;
		std::exception_ptr failure;
	} context{*this, {}};
	static const ListOperations operations{
		[](void *state, const char *text) noexcept {
			auto &operation = *static_cast<Context *>(state);
			return GuardEngineCallback(operation.failure, false, [&] {
				auto &completion = operation.completion;
				completion.lb->SetList(text, completion.separator, completion.typesep);
				return true;
			});
		},
		[](void *state, int *count) noexcept {
			auto &operation = *static_cast<Context *>(state);
			return GuardEngineCallback(operation.failure, false, [&] {
				*count = operation.completion.lb->Length();
				return true;
			});
		},
		[](void *state, size_t count) noexcept {
			auto &operation = *static_cast<Context *>(state);
			return GuardEngineCallback(operation.failure, static_cast<int *>(nullptr), [&] {
				auto &matrix = operation.completion.sortMatrix;
				matrix.resize(count);
				return matrix.data();
			});
		},
		[](void *state, const void *sortContext, CompareItems precedes) noexcept {
			auto &matrix = static_cast<Context *>(state)->completion.sortMatrix;
			std::sort(matrix.begin(), matrix.end(), [=](int a, int b) {
				return precedes(sortContext, a, b);
			});
		},
	};
	notex_autocomplete_list(list, static_cast<unsigned char>(separator), static_cast<unsigned char>(typesep),
		static_cast<int>(autoSort), ignoreCase, &context, &operations);
	if (context.failure)
		std::rethrow_exception(context.failure);
}

int AutoComplete::GetSelection() const { return lb->GetSelection(); }
std::string AutoComplete::GetValue(int item) const { return lb->GetValue(item); }

void AutoComplete::Show(bool show) {
	lb->Show(show);
	if (show)
		lb->Select(0);
}

void AutoComplete::Cancel() noexcept {
	if (lb->Created()) {
		lb->Clear();
		lb->Destroy();
		active = false;
	}
}

void AutoComplete::Move(int delta) {
	lb->Select(notex_autocomplete_move(lb->GetSelection(), lb->Length(), delta));
}

void AutoComplete::Select(const char *word) {
	struct Selection {
		const AutoComplete &completion;
		std::string item;
		std::exception_ptr failure;
	} context{*this, {}, {}};
	const size_t count = std::min(sortMatrix.size(), static_cast<size_t>(std::max(lb->Length(), 0)));
	const int location = notex_autocomplete_select(word, sortMatrix.data(), count,
		static_cast<int>(autoSort), ignoreCase, ignoreCaseBehaviour == CaseInsensitiveBehaviour::RespectCase,
		&context, [](void *selection, int index) noexcept {
			auto &selectionContext = *static_cast<Selection *>(selection);
			return GuardEngineCallback(selectionContext.failure, static_cast<const char *>(nullptr), [&] {
				selectionContext.item = selectionContext.completion.GetValue(index);
				return selectionContext.item.c_str();
			});
		});
	if (context.failure)
		std::rethrow_exception(context.failure);
	if (location >= 0 || !autoHide)
		lb->Select(location);
	else
		Cancel();
}

}

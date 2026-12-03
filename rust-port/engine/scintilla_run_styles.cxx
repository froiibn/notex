// Adapts Scintilla's template storage ABI to Rust sparse style editing.
// Copyright 1998-2007 by Neil Hodgson. See ../../scintilla/License.txt.

#include <algorithm>
#include <array>
#include <climits>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <stdexcept>
#include <string_view>
#include <vector>

#include "Debugging.h"
#include "SplitVector.h"
#include "Partitioning.h"
#include "RunStyles.h"

using namespace Scintilla::Internal;

struct RunOperations {
	ptrdiff_t (*runs)(const void *);
	ptrdiff_t (*partitionFrom)(const void *, ptrdiff_t);
	ptrdiff_t (*position)(const void *, ptrdiff_t);
	ptrdiff_t (*styleCount)(const void *);
	int (*style)(const void *, ptrdiff_t);
	void (*insert)(void *, void *, ptrdiff_t, ptrdiff_t, int);
	void (*insertPair)(void *, void *, ptrdiff_t, ptrdiff_t, ptrdiff_t, int, int);
	void (*remove)(void *, void *, ptrdiff_t);
	void (*shift)(void *, ptrdiff_t, ptrdiff_t);
	void (*setStyle)(void *, ptrdiff_t, int);
};

struct RunStore {
	void *starts;
	void *styles;
	const RunOperations *ops;
};

struct RunFill {
	ptrdiff_t position;
	ptrdiff_t length;
	bool changed;
};

extern "C" {
ptrdiff_t notex_scintilla_run_first(const RunStore *store, ptrdiff_t position) noexcept;
ptrdiff_t notex_scintilla_run_split(RunStore *store, ptrdiff_t position);
void notex_scintilla_run_remove(RunStore *store, ptrdiff_t run);
void notex_scintilla_run_remove_empty(RunStore *store, ptrdiff_t run);
void notex_scintilla_run_merge(RunStore *store, ptrdiff_t run);
RunFill notex_scintilla_run_fill(RunStore *store, ptrdiff_t position, int value, ptrdiff_t length);
void notex_scintilla_run_insert(RunStore *store, ptrdiff_t position, ptrdiff_t length);
void notex_scintilla_run_delete(RunStore *store, ptrdiff_t position, ptrdiff_t length);
ptrdiff_t notex_scintilla_run_next(const RunStore *store, ptrdiff_t position, ptrdiff_t end) noexcept;
bool notex_scintilla_run_all_same(const RunStore *store) noexcept;
ptrdiff_t notex_scintilla_run_find(const RunStore *store, int value, ptrdiff_t start) noexcept;
int notex_scintilla_run_check(const RunStore *store) noexcept;
}

namespace {

template <typename Distance, typename Style>
RunStore MakeStore(const Partitioning<Distance> &starts, const SplitVector<Style> &styles) noexcept {
	using Starts = Partitioning<Distance>;
	using Styles = SplitVector<Style>;
	static const RunOperations operations{
		[](const void *value) -> ptrdiff_t {
			return static_cast<const Starts *>(value)->Partitions();
		},
		[](const void *value, ptrdiff_t position) -> ptrdiff_t {
			return static_cast<const Starts *>(value)->PartitionFromPosition(static_cast<Distance>(position));
		},
		[](const void *value, ptrdiff_t run) -> ptrdiff_t {
			return static_cast<const Starts *>(value)->PositionFromPartition(static_cast<Distance>(run));
		},
		[](const void *value) -> ptrdiff_t {
			return static_cast<const Styles *>(value)->Length();
		},
		[](const void *value, ptrdiff_t run) -> int {
			return static_cast<const Styles *>(value)->ValueAt(run);
		},
		[](void *starts_, void *styles_, ptrdiff_t run, ptrdiff_t position, int style) {
			static_cast<Starts *>(starts_)->InsertPartition(static_cast<Distance>(run), static_cast<Distance>(position));
			static_cast<Styles *>(styles_)->InsertValue(run, 1, static_cast<Style>(style));
		},
		[](void *starts_, void *styles_, ptrdiff_t run, ptrdiff_t first, ptrdiff_t second, int value, int previous) {
			const std::array<Distance, 2> positions {static_cast<Distance>(first), static_cast<Distance>(second)};
			static_cast<Starts *>(starts_)->InsertPartitions(static_cast<Distance>(run), positions.data(), positions.size());
			static_cast<Styles *>(styles_)->Insert(run, static_cast<Style>(value));
			static_cast<Styles *>(styles_)->Insert(run + 1, static_cast<Style>(previous));
		},
		[](void *starts_, void *styles_, ptrdiff_t run) {
			static_cast<Starts *>(starts_)->RemovePartition(static_cast<Distance>(run));
			static_cast<Styles *>(styles_)->DeleteRange(run, 1);
		},
		[](void *value, ptrdiff_t run, ptrdiff_t delta) {
			static_cast<Starts *>(value)->InsertText(static_cast<Distance>(run), static_cast<Distance>(delta));
		},
		[](void *value, ptrdiff_t run, int style) {
			static_cast<Styles *>(value)->SetValueAt(run, static_cast<Style>(style));
		},
	};
	// Query operations take a const RunStore and call only its const callbacks.
	return {const_cast<Starts *>(&starts), const_cast<Styles *>(&styles), &operations};
}

}

namespace Scintilla::Internal {

template <typename Distance, typename Style>
Distance RunStyles<Distance, Style>::RunFromPosition(Distance position) const noexcept {
	const RunStore store = MakeStore(starts, styles);
	return static_cast<Distance>(notex_scintilla_run_first(&store, position));
}

template <typename Distance, typename Style>
Distance RunStyles<Distance, Style>::SplitRun(Distance position) {
	RunStore store = MakeStore(starts, styles);
	return static_cast<Distance>(notex_scintilla_run_split(&store, position));
}

template <typename Distance, typename Style>
void RunStyles<Distance, Style>::RemoveRun(Distance run) {
	RunStore store = MakeStore(starts, styles);
	notex_scintilla_run_remove(&store, run);
}

template <typename Distance, typename Style>
void RunStyles<Distance, Style>::RemoveRunIfEmpty(Distance run) {
	RunStore store = MakeStore(starts, styles);
	notex_scintilla_run_remove_empty(&store, run);
}

template <typename Distance, typename Style>
void RunStyles<Distance, Style>::RemoveRunIfSameAsPrevious(Distance run) {
	RunStore store = MakeStore(starts, styles);
	notex_scintilla_run_merge(&store, run);
}

template <typename Distance, typename Style>
RunStyles<Distance, Style>::RunStyles() {
	styles.InsertValue(0, 2, 0);
}

template <typename Distance, typename Style>
Distance RunStyles<Distance, Style>::Length() const noexcept {
	return starts.Length();
}

template <typename Distance, typename Style>
Style RunStyles<Distance, Style>::ValueAt(Distance position) const noexcept {
	return styles.ValueAt(starts.PartitionFromPosition(position));
}

template <typename Distance, typename Style>
Distance RunStyles<Distance, Style>::FindNextChange(Distance position, Distance end) const noexcept {
	const RunStore store = MakeStore(starts, styles);
	return static_cast<Distance>(notex_scintilla_run_next(&store, position, end));
}

template <typename Distance, typename Style>
Distance RunStyles<Distance, Style>::StartRun(Distance position) const noexcept {
	return starts.PositionFromPartition(starts.PartitionFromPosition(position));
}

template <typename Distance, typename Style>
Distance RunStyles<Distance, Style>::EndRun(Distance position) const noexcept {
	return starts.PositionFromPartition(starts.PartitionFromPosition(position) + 1);
}

template <typename Distance, typename Style>
FillResult<Distance> RunStyles<Distance, Style>::FillRange(Distance position, Style value, Distance fillLength) {
	RunStore store = MakeStore(starts, styles);
	const RunFill result = notex_scintilla_run_fill(&store, position, value, fillLength);
	return {result.changed, static_cast<Distance>(result.position), static_cast<Distance>(result.length)};
}

template <typename Distance, typename Style>
void RunStyles<Distance, Style>::SetValueAt(Distance position, Style value) {
	FillRange(position, value, 1);
}

template <typename Distance, typename Style>
void RunStyles<Distance, Style>::InsertSpace(Distance position, Distance insertLength) {
	RunStore store = MakeStore(starts, styles);
	notex_scintilla_run_insert(&store, position, insertLength);
}

template <typename Distance, typename Style>
void RunStyles<Distance, Style>::DeleteAll() {
	starts = Partitioning<Distance>();
	styles = SplitVector<Style>();
	styles.InsertValue(0, 2, 0);
}

template <typename Distance, typename Style>
void RunStyles<Distance, Style>::DeleteRange(Distance position, Distance deleteLength) {
	RunStore store = MakeStore(starts, styles);
	notex_scintilla_run_delete(&store, position, deleteLength);
}

template <typename Distance, typename Style>
Distance RunStyles<Distance, Style>::Runs() const noexcept {
	return starts.Partitions();
}

template <typename Distance, typename Style>
bool RunStyles<Distance, Style>::AllSame() const noexcept {
	const RunStore store = MakeStore(starts, styles);
	return notex_scintilla_run_all_same(&store);
}

template <typename Distance, typename Style>
bool RunStyles<Distance, Style>::AllSameAs(Style value) const noexcept {
	return AllSame() && styles.ValueAt(0) == value;
}

template <typename Distance, typename Style>
Distance RunStyles<Distance, Style>::Find(Style value, Distance start) const noexcept {
	const RunStore store = MakeStore(starts, styles);
	return static_cast<Distance>(notex_scintilla_run_find(&store, value, start));
}

template <typename Distance, typename Style>
void RunStyles<Distance, Style>::Check() const {
	const RunStore store = MakeStore(starts, styles);
	const char *const errors[] = {
		nullptr,
		"RunStyles: Length can not be negative.",
		"RunStyles: Must always have 1 or more partitions.",
		"RunStyles: Partitions and styles different lengths.",
		"RunStyles: Partition is 0 length.",
		"RunStyles: Unused style at end changed.",
		"RunStyles: Style of a partition same as previous.",
	};
	const int error = notex_scintilla_run_check(&store);
	if (error)
		throw std::runtime_error(errors[error]);
}

template class RunStyles<int, int>;
template class RunStyles<int, char>;
#if (PTRDIFF_MAX != INT_MAX) || defined(__HAIKU__) || defined(PTRDIFF_DOESNT_ALIAS_INT)
template class RunStyles<ptrdiff_t, int>;
template class RunStyles<ptrdiff_t, char>;
#endif

}

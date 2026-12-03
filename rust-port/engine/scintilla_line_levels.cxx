// Native Scintilla line-level and tab-stop storage for Rust policy.
// Copyright 1998-2009 by Neil Hodgson. See ../../scintilla/License.txt.

#include <algorithm>
#include <cstddef>
#include <cstdint>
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

extern "C" {
int notex_fold_level_after_removal(int previous, int removed, bool lastLine) noexcept;
Sci::Line notex_fold_level_parent(const int *before, size_t beforeLength,
	const int *after, size_t afterLength, Sci::Line line) noexcept;
size_t notex_tabstop_lower_bound(const int *stops, size_t length, int x) noexcept;
int notex_tabstop_next(const int *stops, size_t length, int x) noexcept;
}

static_assert(static_cast<int>(FoldLevel::Base) == 0x400 && static_cast<int>(FoldLevel::HeaderFlag) == 0x2000 &&
	static_cast<int>(FoldLevel::NumberMask) == 0xfff);

void LineLevels::RemoveLine(Sci::Line line) {
	const Sci::Line count = levels.Length();
	if (line < 0 || line >= count)
		return;
	const int prior = line > 0 ? notex_fold_level_after_removal(levels[line - 1], levels[line], line == count - 2) : 0;
	levels.Delete(line);
	if (line > 0)
		levels[line - 1] = prior;
}

Sci::Line LineLevels::GetFoldParent(Sci::Line line) const noexcept {
	const auto gap = levels.GapPosition();
	const auto following = levels.Length() - gap;
	const int *before = gap ? levels.ElementPointer(0) : nullptr;
	const int *after = following ? levels.ElementPointer(gap) : nullptr;
	return notex_fold_level_parent(before, gap, after, following, line);
}

}

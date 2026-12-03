#ifndef NOTEX_REGEX_POLICY_FFI_H
#define NOTEX_REGEX_POLICY_FFI_H
#include <cstddef>
#include <cstdint>
extern "C" {
struct NotexRegexUtf16Cursor {
	ptrdiff_t position, end;
	uint16_t characters[2];
	int index, utf8Length, utf16Length;
};
using NotexRegexByte = unsigned char (*)(void *, ptrdiff_t) noexcept;
void notex_regex_utf16_cursor(NotexRegexUtf16Cursor *, unsigned int, void *, NotexRegexByte) noexcept;
int notex_regex_direction(ptrdiff_t, ptrdiff_t, int) noexcept;
unsigned int notex_regex_empty_policy(unsigned int, bool, bool) noexcept;
struct NotexRegexContinuation { ptrdiff_t position, end, continuationEnd; bool modified; };
bool notex_regex_is_continuation(bool, bool, ptrdiff_t, ptrdiff_t, ptrdiff_t, int) noexcept;
void notex_regex_modified(NotexRegexContinuation *, bool, unsigned int, ptrdiff_t, ptrdiff_t) noexcept;
using NotexRegexNext = ptrdiff_t (*)(void *, ptrdiff_t) noexcept;
ptrdiff_t notex_regex_next_character(ptrdiff_t, bool, void *, NotexRegexByte, NotexRegexNext) noexcept;
bool notex_regex_line_boundary(ptrdiff_t, ptrdiff_t, bool, void *, NotexRegexByte) noexcept;
struct NotexRegexRange { ptrdiff_t start, end; };
using NotexRegexQuery = int (*)(void *, unsigned int, ptrdiff_t, ptrdiff_t, NotexRegexRange *) noexcept;
int notex_regex_select(ptrdiff_t, ptrdiff_t, bool, bool, bool, bool, void *, NotexRegexQuery, NotexRegexRange *) noexcept;
}
static_assert(sizeof(wchar_t) == sizeof(uint16_t));
static_assert(sizeof(NotexRegexUtf16Cursor) == 32);
#endif

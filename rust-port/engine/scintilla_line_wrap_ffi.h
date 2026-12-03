#ifndef NOTEX_SCINTILLA_LINE_WRAP_FFI_H
#define NOTEX_SCINTILLA_LINE_WRAP_FFI_H

#include <cstddef>

struct LineWrapRequest {
	const unsigned char *text;
	const unsigned char *styles;
	ptrdiff_t length;
	double width;
	double indent;
	int mode;
	bool utf8;
};

struct LineWrapOperations {
	double (*position)(void *, ptrdiff_t) noexcept;
	ptrdiff_t (*boundary)(void *, ptrdiff_t, int, bool) noexcept;
	ptrdiff_t (*discardCombined)(void *, ptrdiff_t, ptrdiff_t) noexcept;
	bool (*addLineStart)(void *, ptrdiff_t) noexcept;
};

extern "C" bool notex_line_wrap(const LineWrapRequest *request, void *context, const LineWrapOperations *ops) noexcept;

#endif

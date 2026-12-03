#ifndef NOTEX_REGEX_FORMAT_FFI_H
#define NOTEX_REGEX_FORMAT_FFI_H
#include <cstddef>
#include <cstdint>
extern "C" {
struct NotexRegexCapture { const uint16_t *data; size_t length; bool matched; int number; };
using NotexRegexCaptureQuery = bool (*)(void *, unsigned int, int, const uint16_t *, size_t, NotexRegexCapture *) noexcept;
void *notex_regex_format(const uint16_t *, size_t, bool, void *, NotexRegexCaptureQuery, NotexRegexCapture *) noexcept;
void notex_regex_format_drop(void *) noexcept;
}
#endif

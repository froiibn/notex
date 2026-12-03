#ifndef NOTEX_RUST_REGEX_FFI_H
#define NOTEX_RUST_REGEX_FFI_H
#include <cstddef>
#include <cstdint>
extern "C" {
using NotexRegexDocumentByte=unsigned char (*)(void *,ptrdiff_t) noexcept;
using NotexRegexDocumentQuery=ptrdiff_t (*)(void *,unsigned int,ptrdiff_t) noexcept;
using NotexRegexDocumentCopy=void (*)(void *,ptrdiff_t,unsigned char *,size_t) noexcept;
void *notex_regex_new() noexcept;
void notex_regex_drop(void *) noexcept;
ptrdiff_t notex_regex_find(void *,void *,ptrdiff_t,ptrdiff_t,const char *,bool,unsigned int,ptrdiff_t *,NotexRegexDocumentByte,NotexRegexDocumentQuery,NotexRegexDocumentCopy) noexcept;
const char *notex_regex_error(const void *) noexcept;
void *notex_regex_document(const void *,unsigned int) noexcept;
void notex_regex_modified_document(void *,const void *,unsigned int,ptrdiff_t,ptrdiff_t) noexcept;
void notex_regex_deleted_document(void *,const void *) noexcept;
const char *notex_regex_substitute(void *,void *,bool,const char *,ptrdiff_t *,NotexRegexDocumentByte,NotexRegexDocumentQuery,NotexRegexDocumentCopy) noexcept;
}
#endif

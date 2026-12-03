#ifndef NOTEX_DOCUMENT_FIND_POLICY_FFI_H
#define NOTEX_DOCUMENT_FIND_POLICY_FFI_H
extern "C"{
struct NotexDocumentFindFrame{const unsigned char*left;size_t leftLength;const unsigned char*right;size_t total;unsigned char*folded;size_t foldedLength;bool word,wordStart,caseSensitive;};
using NotexDocumentFindCallback=bool(*)(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexDocumentFindFrame*,ptrdiff_t*)noexcept;
using NotexDocumentFindFold=size_t(*)(void*,unsigned char*,size_t,const unsigned char*,size_t)noexcept;
ptrdiff_t notex_document_find_policy(void*,ptrdiff_t,ptrdiff_t,const unsigned char*,int,NotexDocumentFindCallback,NotexDocumentFindFold)noexcept;
}
#endif

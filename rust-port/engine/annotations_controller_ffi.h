#ifndef NOTEX_ANNOTATIONS_CONTROLLER_FFI_H
#define NOTEX_ANNOTATIONS_CONTROLLER_FFI_H
#include <cstddef>
#include <cstdint>
#include <exception>
struct NotexAnnotationHeader{int16_t style,rows;int length;};
struct NotexAnnotationLayout{NotexAnnotationHeader header;size_t size;};
struct NotexAnnotationsFrame{char*old;char*record;NotexAnnotationLayout layout;};
using NotexAnnotationsCallback=bool(*)(void*,unsigned int,ptrdiff_t,NotexAnnotationsFrame*,ptrdiff_t*)noexcept;
extern "C" void notex_annotations_controller(void*,unsigned int,ptrdiff_t,int,const unsigned char*,const unsigned char*,NotexAnnotationsCallback)noexcept;
#endif

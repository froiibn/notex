#ifndef NOTEX_IMAGES_CONTROLLER_FFI_H
#define NOTEX_IMAGES_CONTROLLER_FFI_H
#include <cstddef>
#include <cstdint>
#include <exception>
struct NotexImageHeader{int width,height,colours,bytes;};
struct NotexImageRect{double left,top,right,bottom;};
struct NotexImageFrame{NotexImageHeader header;unsigned char*pixels;size_t size;NotexImageRect rect;unsigned int value;int first,y,last;unsigned int*palette;const char*line;};
using NotexImageCallback=bool(*)(void*,unsigned int,ptrdiff_t,ptrdiff_t,NotexImageFrame*,ptrdiff_t*)noexcept;
extern "C" ptrdiff_t notex_images_controller(void*,unsigned int,const char*,const unsigned char*const*,ptrdiff_t,ptrdiff_t,ptrdiff_t,ptrdiff_t,NotexImageCallback)noexcept;
extern "C" uint32_t notex_xpm_pixel_at(const unsigned char*,size_t,int,int,const uint32_t*,int,int)noexcept;
extern "C" int notex_rgba_count_bytes(int,int)noexcept;
extern "C" float notex_rgba_scaled(int,float)noexcept;
extern "C" float notex_rgba_default_scale()noexcept;
extern "C" void notex_rgba_pixel_at(unsigned char*,size_t,int,int,int,uint32_t)noexcept;
#endif

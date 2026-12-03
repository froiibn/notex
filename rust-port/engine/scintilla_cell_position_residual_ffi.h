#pragma once
#include <cstddef>
struct NotexCellPositionPoint { double x; double y; };
using NotexCellPositionRead=ptrdiff_t (*)(const void *,unsigned,ptrdiff_t)noexcept;
using NotexCellPositionWidth=double (*)(const void *,int,int)noexcept;
extern "C" ptrdiff_t notex_cell_position_residual(const void *,NotexCellPositionRead,unsigned,ptrdiff_t)noexcept;
extern "C" NotexCellPositionPoint notex_cell_position_point(const void *,NotexCellPositionWidth,const int *,int,int,int,int,int,int,double)noexcept;

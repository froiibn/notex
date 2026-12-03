#pragma once
#include <exception>
extern "C"{struct NotexSubstyleControlFrame{int block,value,extra;};int notex_substyle_increment(int)noexcept;
int notex_substyle_control(void*,unsigned,int,int,int,int,int*,bool(*)(void*,unsigned,NotexSubstyleControlFrame*)noexcept)noexcept;}

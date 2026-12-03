struct NotexLineLevelRequest{ptrdiff_t line,count,gap,index;int value;const int*pointer;ptrdiff_t result;};
extern "C" bool notex_line_level_control(int,void*,bool(*)(void*,int,NotexLineLevelRequest*)noexcept,NotexLineLevelRequest*)noexcept;
#define NOTEX_LINE_LEVEL_CONTEXT \
 struct Context{LineLevels&v;std::exception_ptr failure;};Context c{const_cast<LineLevels&>(*this),{}}; \
 const auto call=[](void*opaque,int op,NotexLineLevelRequest*r)noexcept{auto&c=*static_cast<Context*>(opaque);return GuardEngineCallback(c.failure,false,[&]{switch(op){ \
 case 0:r->count=c.v.levels.Length();break;case 1:r->gap=c.v.levels.GapPosition();break;case 2:r->value=c.v.levels[r->index];break; \
 case 3:c.v.levels.Delete(r->line);break;case 4:c.v.levels[r->index]=r->value;break;case 5:r->pointer=c.v.levels.ElementPointer(r->index);break;default:return false;}return true;});};
void LineLevels::RemoveLine(Sci::Line line){NOTEX_LINE_LEVEL_CONTEXT NotexLineLevelRequest r{};r.line=line;notex_line_level_control(0,&c,call,&r);if(c.failure)std::rethrow_exception(c.failure);}
Sci::Line LineLevels::GetFoldParent(Sci::Line line)const noexcept{NOTEX_LINE_LEVEL_CONTEXT NotexLineLevelRequest r{};r.line=line;notex_line_level_control(1,&c,call,&r);return r.result;}
#undef NOTEX_LINE_LEVEL_CONTEXT

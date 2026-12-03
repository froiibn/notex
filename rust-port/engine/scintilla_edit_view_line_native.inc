struct NotexLineValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexLineRequest{ptrdiff_t line=0,visible=0;int x=0,subline=0;unsigned int phase=0,pad=0;PRectangle rect{};};
static_assert(sizeof(NotexLineValue)==64&&sizeof(NotexLineRequest)==64);
extern "C"{using NotexLineCall=bool(*)(void *,unsigned int,size_t,NotexLineValue *)noexcept;bool notex_edit_view_line(void *,NotexLineCall,const NotexLineRequest *)noexcept;}

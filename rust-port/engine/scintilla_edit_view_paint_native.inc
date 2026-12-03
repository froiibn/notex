struct NotexPaintValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexPaintRequest{PRectangle area{},client{};};
struct NotexPaintLine{ptrdiff_t document=0,visible=0;int x=0,subline=0;unsigned int phase=0,pad=0;PRectangle rect{};};
struct NotexPaintBraces{ptrdiff_t start=0,end=0;int highlight=0;unsigned int ignore=0;};
static_assert(sizeof(NotexPaintValue)==64&&sizeof(NotexPaintRequest)==64&&sizeof(NotexPaintLine)==64&&sizeof(NotexPaintBraces)==24);
extern "C"{using NotexPaintCall=bool(*)(void *,unsigned int,size_t,NotexPaintValue *)noexcept;bool notex_edit_view_paint(void *,NotexPaintCall,const NotexPaintRequest *)noexcept;}

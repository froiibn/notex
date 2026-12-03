struct NotexPrintValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexPrintRequest{ptrdiff_t first=0,last=0;int left=0,top=0,right=0,bottom=0;unsigned int draw=0,pad=0;};
struct NotexPrintLine{ptrdiff_t document=0,visible=0;int x=0,subline=0;PRectangle rect{};};
static_assert(sizeof(NotexPrintValue)==64&&sizeof(NotexPrintRequest)==40&&sizeof(NotexPrintLine)==56);
extern "C"{using NotexPrintCall=bool(*)(void *,unsigned int,size_t,NotexPrintValue *)noexcept;bool notex_edit_view_print(void *,NotexPrintCall,const NotexPrintRequest *,ptrdiff_t *)noexcept;}

struct NotexCallTipState {
 size_t highlightStart,highlightEnd;intptr_t pos;
 int lineHeight,offset,tab,inset,arrow,border,vertical,code,click;
 bool above,useStyle,inMode;
 unsigned bg,unselected,selected,shade,light;
 double up[4],down[4];
};
struct NotexCallTipRequest {NotexCallTipState state{};intptr_t i[4]{};double f[8]{};const unsigned char*text=nullptr;size_t length=0;};
using NotexCallTipCall=bool(*)(void*,int,NotexCallTipRequest*)noexcept;
extern "C" {
NotexCallTipState notex_call_tip_defaults()noexcept;
size_t notex_call_tip_chunk_length(size_t,size_t)noexcept;
unsigned notex_call_tip_text_colour(bool,unsigned,unsigned)noexcept;
int notex_call_tip_ascent(double,double)noexcept;
bool notex_call_tip_control(int,void*,NotexCallTipCall,NotexCallTipRequest*)noexcept;
bool notex_call_tip_arrow(void*,bool(*)(void*,int,const double*,unsigned)noexcept,const double*,bool,unsigned,unsigned)noexcept;
}
struct CallTip::NotexContext {
 CallTip &tip;Surface *surface=nullptr;std::exception_ptr failure;
 const char *definition=nullptr;const std::shared_ptr<Font> *font=nullptr;
 Sci::Position pos=0;Point point{};int textHeight=0;int codePage=0;
 std::optional<std::vector<size_t>> ends;
 static bool Call(void*,int,NotexCallTipRequest*)noexcept;
 void Run(int method,NotexCallTipRequest &r){notex_call_tip_control(method,this,Call,&r);if(failure)std::rethrow_exception(failure);}
};

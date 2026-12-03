#include <cstring>
#define notex_d2d_text_setup_reference notex_d2d_font_setup_reference
#define notex_compare_windows_d2d_text_reference notex_d2d_font_text_replay
#include "native_windows_d2d_text_reference.cxx"
#undef notex_compare_windows_d2d_text_reference
#undef notex_d2d_text_setup_reference
#include "WinTypes.h"
#include "PlatWin.h"
extern "C" int notex_compare_windows_d2d_font_reference(){
 const int text=notex_d2d_font_text_replay();if(text)return text;
 try{
  size_t count=0;
  for(int weight:{-2147483647,-1,0,1,999,1000,2147483647})for(int stretch:{-2147483647,-1,0,1,9,10,2147483647})for(const char*locale:{"en-us","/"})for(double size:{0.0,12.5})for(bool italic:{false,true}){
   FontParameters fp("Consolas",size,static_cast<FontWeight>(weight),italic,FontQuality::QualityLcdOptimized,Technology::DirectWrite,CharacterSet::Ansi,locale,static_cast<FontStretch>(stretch));auto fa=NotexD2DOriginalFont(fp),fb=NotexD2DPortFont(fp);
   const auto*a=dynamic_cast<const FontWin*>(fa.get());const auto*b=dynamic_cast<const FontWin*>(fb.get());if(!a||!b)return 10;
   HFONT ha=a->HFont(),hb=b->HFont();if(bool(ha)!=bool(hb)){std::fprintf(stderr,"D2D font presence weight%d stretch%d locale%s\n",weight,stretch,locale);return 11;}
   if(ha){LOGFONTW la{},lb{};const int ra=GetObjectW(ha,sizeof(la),&la),rb=GetObjectW(hb,sizeof(lb),&lb);DeleteObject(ha);DeleteObject(hb);if(ra!=rb||std::memcmp(&la,&lb,sizeof(la))){std::fprintf(stderr,"D2D LOGFONT weight%d stretch%d locale%s height%ld/%ld weight%ld/%ld\n",weight,stretch,locale,la.lfHeight,lb.lfHeight,la.lfWeight,lb.lfWeight);return 12;}}
   auto ca=a->Duplicate(),cb=b->Duplicate();HFONT hca=ca->HFont(),hcb=cb->HFont();if(bool(hca)!=bool(hcb))return 13;if(hca)DeleteObject(hca);if(hcb)DeleteObject(hcb);count++;
  }
  std::printf("real DirectWrite font original/Rust: %zu clamp/locale/HFONT/clone cases passed\n",count);return 0;
 }catch(const std::exception&e){std::fprintf(stderr,"D2D font test: %s\n",e.what());return 14;}
}

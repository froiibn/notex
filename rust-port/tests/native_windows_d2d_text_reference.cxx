#define notex_compare_windows_d2d_draw_reference notex_d2d_text_setup_reference
#include "native_windows_d2d_draw_reference.cxx"
#undef notex_compare_windows_d2d_draw_reference
namespace{
std::string encoded(std::wstring_view text,int page){const int cp=page? page:CP_ACP;const int length=WideCharToMultiByte(cp,0,text.data(),static_cast<int>(text.size()),nullptr,0,nullptr,nullptr);std::string result(length,0);WideCharToMultiByte(cp,0,text.data(),static_cast<int>(text.size()),result.data(),length,nullptr,nullptr);return result;}
bool widths(Surface&a,Surface&b,Font*fa,Font*fb,std::string_view text,bool force){
 std::vector<double>aa(text.size()+2,-123456.25),bb=aa;if(force){a.MeasureWidthsUTF8(fa,text,aa.data());b.MeasureWidthsUTF8(fb,text,bb.data());}else{a.MeasureWidths(fa,text,aa.data());b.MeasureWidths(fb,text,bb.data());}
 const double wa=force?a.WidthTextUTF8(fa,text):a.WidthText(fa,text),wb=force?b.WidthTextUTF8(fb,text):b.WidthText(fb,text);
 if(aa!=bb||wa!=wb){std::fprintf(stderr,"D2D width mismatch force%d size%zu width%.17g %.17g\n",force,text.size(),wa,wb);for(size_t i=0;i<aa.size();i++)if(aa[i]!=bb[i])std::fprintf(stderr," at%zu %.17g %.17g\n",i,aa[i],bb[i]);return false;}return true;
}
}
extern "C" int notex_compare_windows_d2d_text_reference(){
 try{
  if(!NotexD2DOriginalLoadD2D()||!NotexD2DPortLoadD2D())return 1;
  Canvas original(false),port(true);
  size_t count=0,rasters=0;
  const std::wstring_view samples[]={L"",L"Hello Notex 123 ",L"office ffi fi fl",L"\uD55C\uAE00 \u65E5\u672C\u8A9E \u4E2D\u6587",L"e\u0301 \U0001F600\U0001F680",L"\t   ",std::wstring_view(L"A\0B",3)};
  for(const char*face:{"Consolas","Candara","Segoe UI"})for(double size:{0.0,9.5,17.0})for(bool italic:{false,true}){
   FontParameters fp(face,size,FontWeight::Normal,italic,FontQuality::QualityNonAntialiased,Technology::DirectWrite,CharacterSet::Ansi,"en-us",FontStretch::Normal);auto fa=NotexD2DOriginalFont(fp),fb=NotexD2DPortFont(fp);
   for(int metric=0;metric<5;metric++){const auto measure=[&](Surface&s,Font*f){switch(metric){case 0:return s.Ascent(f);case 1:return s.Descent(f);case 2:return s.InternalLeading(f);case 3:return s.Height(f);default:return s.AverageCharWidth(f);}};if(measure(*original.surface,fa.get())!=measure(*port.surface,fb.get()))return 2;}
   for(int cp:{0,1252,932,936,949,950,1361,65001}){
    original.surface->SetMode(SurfaceMode(cp,false));port.surface->SetMode(SurfaceMode(cp,false));
    for(auto sample:samples){const std::string text=encoded(sample,cp),utf8=encoded(sample,65001);if(!widths(*original.surface,*port.surface,fa.get(),fb.get(),text,false)||!widths(*original.surface,*port.surface,fa.get(),fb.get(),utf8,true))return 3;count+=2;}
    const auto text=encoded(samples[3],cp),utf8=encoded(samples[4],65001);
    for(int draw=0;draw<6;draw++){
     original.begin();port.begin();const PRectangle rc(3.5,4.25,89.5,44.25);const ColourRGBA fore(225,230,233),back(24,34,44,127);
     for(auto pair:{std::pair<Surface*,Font*>(original.surface.get(),fa.get()),std::pair<Surface*,Font*>(port.surface.get(),fb.get())})switch(draw){case 0:pair.first->DrawTextNoClip(rc,pair.second,26,text,fore,back);break;case 1:pair.first->DrawTextClipped(rc,pair.second,26,text,fore,back);break;case 2:pair.first->DrawTextTransparent(rc,pair.second,26,text,fore);break;case 3:pair.first->DrawTextNoClipUTF8(rc,pair.second,26,utf8,fore,back);break;case 4:pair.first->DrawTextClippedUTF8(rc,pair.second,26,utf8,fore,back);break;case 5:pair.first->DrawTextTransparentUTF8(rc,pair.second,26,utf8,fore);break;}
     const bool ended=original.end(),ported=port.end();if(ended!=ported||!same(original,port,30+draw,unsigned(rasters)))return 4;rasters++;
    }
   }
  }
  struct OtherFont:Font{}other;for(Surface*s:{original.surface.get(),port.surface.get()}){bool threw=false;try{s->WidthText(&other,"test");}catch(const std::runtime_error&e){threw=std::string(e.what())=="SurfaceD2D::SetFont: wrong Font type.";}if(!threw)return 5;}
  std::printf("real DirectWrite original/Rust: %zu byte-width maps + %zu exact text rasters + metrics/failure/RTTI passed\n",count,rasters);return 0;
 }catch(const std::exception&e){std::fprintf(stderr,"D2D text test: %s\n",e.what());return 6;}
}

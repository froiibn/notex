#define notex_compare_windows_d2d_draw_reference notex_d2d_layout_setup_reference
#include "native_windows_d2d_draw_reference.cxx"
#undef notex_compare_windows_d2d_draw_reference
#include <cmath>
namespace{
struct Screen:IScreenLine{
 std::string text;const Font*normal;const Font*alternate;bool representations=false,wrongLater=false;const Font*other=nullptr;
 std::string_view Text()const override{return text;}size_t Length()const override{return text.size();}
 size_t RepresentationCount()const override{size_t count=0;for(size_t i=0;i<text.size();i++)if(RepresentationWidth(i)>0)count++;return count;}
 XYPOSITION Width()const override{return 640;}XYPOSITION Height()const override{return 80;}XYPOSITION TabWidth()const override{return 48;}XYPOSITION TabWidthMinimumPixels()const override{return 2;}
 const Font*FontOfPosition(size_t at)const override{if(wrongLater&&at>0)return other;return at%3?normal:alternate;}
 XYPOSITION RepresentationWidth(size_t at)const override{return representations&&(text[at]=='\0'||static_cast<unsigned char>(text[at])==1||at%13==5)?23.5:0.0;}
 XYPOSITION TabPositionAfter(XYPOSITION x)const override{return (std::floor(x/48.0)+1.0)*48.0;}
};
bool intervals(const std::vector<Interval>&a,const std::vector<Interval>&b){if(a.size()!=b.size())return false;for(size_t i=0;i<a.size();i++)if(a[i].left!=b[i].left||a[i].right!=b[i].right)return false;return true;}
}
extern "C" int notex_compare_windows_d2d_layout_reference(){
 try{
  if(!NotexD2DOriginalLoadD2D()||!NotexD2DPortLoadD2D())return 1;
  auto sa=NotexD2DOriginalFactory(Technology::DirectWrite),sb=NotexD2DPortFactory(Technology::DirectWrite);
  size_t count=0;
  const std::string samples[]={"","A\tB\tC","office ffi fi fl",std::string("A\0B\1C",5),"\xED\x95\x9C\xEA\xB8\x80 \xF0\x9F\x98\x80 e\xCC\x81","abc \xD7\x90\xD7\x91\xD7\x92 123 \xD8\xA7\xD9\x84\xD8\xB9\xD8\xB1\xD8\xA8\xD9\x8A\xD8\xA9 XYZ"};
  for(double size:{0.0,9.5,17.0}){
   FontParameters fp("Consolas",size,FontWeight::Normal,false,FontQuality::QualityNonAntialiased,Technology::DirectWrite,CharacterSet::Ansi,"en-us",FontStretch::Normal);auto fa=NotexD2DOriginalFont(fp),fb=NotexD2DPortFont(fp);fp.faceName="Candara";fp.italic=true;fp.size=size==0?0:size+2;auto ga=NotexD2DOriginalFont(fp),gb=NotexD2DPortFont(fp);
   for(const auto&text:samples)for(bool representations:{false,true}){
    Screen a,b;a.text=b.text=text;a.normal=fa.get();b.normal=fb.get();a.alternate=ga.get();b.alternate=gb.get();a.representations=b.representations=representations;auto la=sa->Layout(&a),lb=sb->Layout(&b);
    for(double x=-12.5;x<350;x+=1.25)for(bool character:{false,true}){const size_t pa=la->PositionFromX(x,character),pb=lb->PositionFromX(x,character);if(pa!=pb){std::fprintf(stderr,"D2D hit point size%g text%zu rep%d x%g char%d %zu/%zu\n",size,text.size(),representations,x,character,pa,pb);return 2;}count++;}
    for(size_t at=0;at<text.size()+3;at++){const double xa=la->XFromPosition(at),xb=lb->XFromPosition(at);if(xa!=xb){std::fprintf(stderr,"D2D caret size%g text%zu rep%d at%zu %.17g/%.17g\n",size,text.size(),representations,at,xa,xb);return 3;}count++;}
    for(size_t start=0;start<text.size()+2;start++)for(size_t end=0;end<text.size()+2;end++){const auto aa=la->FindRangeIntervals(start,end),bb=lb->FindRangeIntervals(start,end);if(!intervals(aa,bb)){std::fprintf(stderr,"D2D intervals size%g text%zu rep%d range%zu/%zu count%zu/%zu\n",size,text.size(),representations,start,end,aa.size(),bb.size());return 4;}count++;}
   }
  }
  // A null screen never calls a virtual getter and produces an empty layout.
  auto na=sa->Layout(nullptr),nb=sb->Layout(nullptr);if(na->PositionFromX(5,false)!=nb->PositionFromX(5,false)||na->XFromPosition(3)!=nb->XFromPosition(3)||!intervals(na->FindRangeIntervals(0,3),nb->FindRangeIntervals(0,3)))return 5;
  struct OtherFont:Font{}other;FontParameters fp("Consolas",12,FontWeight::Normal,false,FontQuality::QualityDefault,Technology::DirectWrite,CharacterSet::Ansi,"en-us",FontStretch::Normal);auto fa=NotexD2DOriginalFont(fp),fb=NotexD2DPortFont(fp);Screen a,b;a.text=b.text="ab";a.normal=a.alternate=fa.get();b.normal=b.alternate=fb.get();a.wrongLater=b.wrongLater=true;a.other=b.other=&other;
  for(auto pair:{std::pair<Surface*,Screen*>(sa.get(),&a),std::pair<Surface*,Screen*>(sb.get(),&b)}){bool threw=false;try{pair.first->Layout(pair.second);}catch(const std::runtime_error&e){threw=std::string(e.what())=="FillTextLayoutFormats: wrong Font type.";}if(!threw)return 6;}
  std::printf("real DirectWrite layout original/Rust: %zu hit/caret/RTL interval/representation cases + null/failure paths passed\n",count);return 0;
 }catch(const std::exception&e){std::fprintf(stderr,"D2D line-layout test: %s\n",e.what());return 7;}
}


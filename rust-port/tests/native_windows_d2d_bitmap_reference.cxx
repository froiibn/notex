// Reuse the independently compiled SDK setup and bitmap inspection helpers.
// Rename its entry point so the integration harness can compile both gates.
#define notex_compare_windows_d2d_draw_reference notex_d2d_bitmap_setup_reference
#include "native_windows_d2d_draw_reference.cxx"
#undef notex_compare_windows_d2d_draw_reference
namespace{
void bitmapDraw(Surface&s,int kind,unsigned index,Surface&pattern){
 const double fraction=(index%4)*0.25-0.5;const PRectangle rc(4+fraction,5-fraction,12+(index%63)+fraction,13+(index%47)-fraction);const unsigned alpha[]={0,1,63,127,192,254,255};
 const ColourRGBA fill(31,172,225,alpha[index%7]),line(246,39,114,alpha[(index/7)%7]);const FillStroke fs(fill,line,double(index%5)+0.5);
 switch(kind){
  case 7:s.FillRectangle(rc,pattern);break;
  case 10:{const std::vector<ColourStop>stops{{0,fill},{0.375,line},{1,ColourRGBA(27,240,40,alpha[(index/3)%7])}};s.GradientRectangle(rc,stops,Surface::GradientOptions(index%3));break;}
  case 11:{const int width=1+index%19,height=1+(index/3)%17;std::vector<unsigned char>pixels(width*height*4);for(size_t i=0;i<pixels.size();i++)pixels[i]=static_cast<unsigned char>(i*73+index);s.DrawRGBAImage(rc,width,height,pixels.data());break;}
  case 13:{const unsigned ends[]={0,1,2,16,32,17,18,33,34,255};s.Stadium(rc,fs,static_cast<Surface::Ends>(ends[index%10]));break;}
  case 14:s.Copy(rc,Point(double(index%4),double(index%3)),pattern);break;
 }
}
}
extern "C" int notex_compare_windows_d2d_bitmap_reference(){
 try{
  if(!NotexD2DOriginalLoadD2D()||!NotexD2DPortLoadD2D())return 1;
  Canvas original(false),port(true);
  size_t count=0;
  auto patternOriginal=original.surface->AllocatePixMap(19,17);auto patternPort=port.surface->AllocatePixMap(19,17);
  for(Surface*p:{patternOriginal.get(),patternPort.get()}){p->FillRectangle(PRectangle(0,0,19,17),ColourRGBA(72,192,11));p->FillRectangle(PRectangle(2,2,8,10),ColourRGBA(123,6,219));p->FlushDrawing();}
  for(int kind:{7,10,11,13,14})for(unsigned index=0;index<294;index++){
   original.begin();port.begin();bitmapDraw(*original.surface,kind,index,*patternOriginal);bitmapDraw(*port.surface,kind,index,*patternPort);const bool ended=original.end(),ported=port.end();if(ended!=ported)return 2;if(!same(original,port,kind,index))return 3;count++;
  }
  // Native RTTI boundaries must preserve exception types and diagnostic text.
  for(int kind:{7,14}){
   bool aa=false,bb=false;try{if(kind==7)original.surface->FillRectangle(PRectangle(1,2,3,4),*patternPort);else original.surface->Copy(PRectangle(1,2,3,4),Point(),*patternPort);}catch(const std::exception&e){aa=kind==7?std::string(e.what())=="SurfaceD2D::FillRectangle: wrong Surface type.":dynamic_cast<const std::bad_cast*>(&e)!=nullptr;}
   try{if(kind==7)port.surface->FillRectangle(PRectangle(1,2,3,4),*patternOriginal);else port.surface->Copy(PRectangle(1,2,3,4),Point(),*patternOriginal);}catch(const std::exception&e){bb=kind==7?std::string(e.what())=="SurfaceD2D::FillRectangle: wrong Surface type.":dynamic_cast<const std::bad_cast*>(&e)!=nullptr;}if(!aa||!bb)return 4;
  }
  // Single-stop collections and zero-sized images take actual SDK error
  // paths rather than a rasterizer implemented in the test fixture.
  for(unsigned variant=0;variant<6;variant++){
   original.begin();port.begin();for(Surface*s:{original.surface.get(),port.surface.get()}){
    if(variant<4){std::vector<ColourStop>stops;stops.emplace_back(variant&1?0.0:1.0,ColourRGBA(21,37,97,127));s->GradientRectangle(PRectangle(3,4,35,41),stops,Surface::GradientOptions(variant%2));}
    else{const unsigned char pixel[]={255,1,3,255};s->DrawRGBAImage(PRectangle(4,5,17,22),0,variant==4?0:1,pixel);}
   }const bool ended=original.end(),ported=port.end();if(ended!=ported||!same(original,port,10,999+variant))return 5;count++;
  }
  std::printf("real Direct2D original/Rust: %zu gradient/image/stadium/pattern/copy rasters + RTTI paths passed\n",count);return 0;
 }catch(const std::exception&e){std::fprintf(stderr,"D2D bitmap test: %s\n",e.what());return 6;}
}

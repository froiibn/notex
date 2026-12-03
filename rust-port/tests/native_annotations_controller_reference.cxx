#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <limits>
#include <memory>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
#include "Position.h"
#include "notex_annotations_controller_ffi.h"
namespace NotexAnnotationsControllerReference{
#include "notex_reference_annotations_controller_helpers.inc"
struct Model;
struct Storage{Model*owner;std::vector<std::unique_ptr<char[]>>data;Sci::Line Length()const{return static_cast<Sci::Line>(data.size());}void EnsureLength(Sci::Line);auto&operator[](Sci::Line n){return data.at(static_cast<size_t>(n));}const auto&operator[](Sci::Line n)const{return data.at(static_cast<size_t>(n));}};
struct Model{Storage annotations{this};int fail=-1;std::vector<std::tuple<int,Sci::Line>>events;void Hit(int op,Sci::Line line){events.emplace_back(op,line);if(static_cast<int>(events.size())==fail)throw std::runtime_error("annotation fixture fault");}int Style(Sci::Line n){Hit(2,n);return n>=0&&n<annotations.Length()?ReadHeader(annotations[n].get()).style:0;}};
void Storage::EnsureLength(Sci::Line n){owner->Hit(4,n);if(n<0||n>100000)throw std::length_error("fixture allocation bound");if(n>Length())data.resize(static_cast<size_t>(n));}
struct Original:Model{void SetText(Sci::Line,const char*);void SetStyle(Sci::Line,int);void SetStyles(Sci::Line,const unsigned char*);};
struct Owned:Model{void SetText(Sci::Line,const char*);void SetStyle(Sci::Line,int);void SetStyles(Sci::Line,const unsigned char*);};
#define LineAnnotation Original
#include "notex_reference_annotations_controller_text.inc"
#include "notex_reference_annotations_controller_style.inc"
#include "notex_reference_annotations_controller_styles.inc"
#undef LineAnnotation
#define LineAnnotation Owned
void LineAnnotation::SetText(Sci::Line line,const char*text){
#include "notex_annotations_controller_text_body.inc"
}
void LineAnnotation::SetStyle(Sci::Line line,int style){
#include "notex_annotations_controller_style_body.inc"
}
void LineAnnotation::SetStyles(Sci::Line line,const unsigned char*styles){
#include "notex_annotations_controller_styles_body.inc"
}
#undef LineAnnotation
bool Equal(const Model&a,const Model&b){if(a.events!=b.events||a.annotations.Length()!=b.annotations.Length())return false;for(Sci::Line i=0;i<a.annotations.Length();++i){const char*x=a.annotations[i].get(),*y=b.annotations[i].get();if(bool(x)!=bool(y))return false;if(!x)continue;const auto hx=ReadHeader(x),hy=ReadHeader(y);if(std::memcmp(&hx,&hy,sizeof hx))return false;const size_t length=sizeof(Header)+static_cast<size_t>(hx.length)*(hx.style==individualStyles?2:1);if(std::memcmp(x,y,length))return false;}return true;}
bool Compare(){size_t cases=0;const std::vector<Sci::Line>lines={-5,-1,0,2,7,12,std::numeric_limits<Sci::Line>::max()};const std::vector<int>styles={-65537,-32768,-1,0,255,256,257,32768,65536,65792};for(int seed=0;seed<80;++seed)for(int kind=0;kind<3;++kind)for(auto line:lines)for(int fail=-1;fail<5;++fail){Original a;Owned b;for(Model*e:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){e->annotations.data.resize(8);for(int i=0;i<8;++i)if((seed+i)%3){const int style=(seed+i)%2?individualStyles:(seed+i)%300;const std::string text=std::string((seed+i)%31,'a')+"\nline";Layout layout{};notex_annotation_text_layout(text.c_str(),text.size(),static_cast<int16_t>(style),&layout);e->annotations[i]=BuildRecord(layout,text.data(),nullptr);}e->fail=fail;}
const std::string text=seed%17==0?std::string(32767,'\n'):std::string(seed%23,'x')+"\r\ny\n";std::vector<unsigned char>bytes(256);for(size_t i=0;i<bytes.size();++i)bytes[i]=static_cast<unsigned char>(i*17+seed);std::string ea,eb;auto run=[&](auto&e){const bool alias=seed%13==0&&line>=0&&line<e.annotations.Length()&&e.annotations[line]&&ReadHeader(e.annotations[line].get()).style==individualStyles;if(kind==0)e.SetText(line,seed%11==0?nullptr:alias?e.annotations[line].get()+sizeof(Header):text.c_str());if(kind==1)e.SetStyle(line,styles[seed%styles.size()]);if(kind==2){const auto old=alias?e.annotations[line].get():nullptr;const unsigned char*p=old?reinterpret_cast<const unsigned char*>(old)+sizeof(Header)+ReadHeader(old).length:bytes.data();e.SetStyles(line,seed%7==0?nullptr:p);}};
try{run(a);}catch(const std::exception&e){ea=e.what();}try{run(b);}catch(const std::exception&e){eb=e.what();}if(ea!=eb||!Equal(a,b)){std::fprintf(stderr,"annotation controller mismatch seed=%d kind=%d line=%lld fail=%d errors=%s/%s events=%zu/%zu\n",seed,kind,static_cast<long long>(line),fail,ea.c_str(),eb.c_str(),a.events.size(),b.events.size());return false;}++cases;}
std::printf("PASS annotations controller: %zu full native-adapter/capacity/conversion/alias/null/negative-line/partial-throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_annotations_controller_reference(){return NotexAnnotationsControllerReference::Compare();}

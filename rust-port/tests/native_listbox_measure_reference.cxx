#include <algorithm>
#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <cstdio>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
#include "Geometry.h"
#include "notex_listbox_measure_ffi.h"
namespace NotexListboxMeasureReference{
using Scintilla::Internal::PRectangle;
struct Model;Model*active=nullptr;
constexpr int SM_CXVSCROLL=2;
struct SurfaceMode{int code;bool bidirectional;SurfaceMode(int c,bool b):code(c),bidirectional(b){}};
struct Surface{Model*owner;explicit Surface(Model*o):owner(o){}~Surface();static std::unique_ptr<Surface>Allocate(int);void Init(void*);void SetMode(SurfaceMode);double WidthText(int*,const char*);double AverageCharWidth(int*);};
struct ListItemData{const char*text;int pixId;};
struct Storage{std::vector<std::string>words;int Count()const{return static_cast<int>(words.size());}ListItemData Get(size_t i)const{return {words.at(i).c_str(),-1};}};
struct Model{static constexpr Scintilla::Internal::Point TextInset{2,0};int seed=0,throwAt=-1,desiredVisibleRows=9,codePage=65001,technology=0,maxItemCharacters=0,dpi=96;unsigned int maxCharWidth=1;PRectangle position;Storage lti;std::unique_ptr<int>fontWin=std::make_unique<int>(1);std::vector<std::tuple<int,int,std::string>>events;
void Hit(int op,int a=0,std::string s={}){events.emplace_back(op,a,std::move(s));if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("measurement fault");}
PRectangle GetPosition(){Hit(0);return position;}int Length(){Hit(1);return lti.Count();}int ItemHeight(){Hit(3);return 10+seed%25;}int MinClientWidth(){Hit(4);return 25+seed%50;}void*GetID(){Hit(18);return this;}int TextOffset(){Hit(15);return seed%4==0?0:18;}void AdjustWindowRect(PRectangle*r,int d){Hit(17,d);r->left-=2;r->right+=2;r->top-=3;r->bottom+=3;}
};
Surface::~Surface(){owner->events.emplace_back(19,0,"");}
std::unique_ptr<Surface>Surface::Allocate(int t){active->Hit(5,t);if(active->seed%7==0)active->codePage=1252;return std::make_unique<Surface>(active);}
void Surface::Init(void*id){owner->Hit(6,id==owner);if(owner->seed%11==0)owner->codePage=932;}
void Surface::SetMode(SurfaceMode mode){owner->Hit(7,mode.code);if(owner->seed%13==0)owner->lti.words.push_back("reentered-init");}
double Surface::WidthText(int*,const char*text){owner->Hit(10,0,text);if(owner->seed%17==0)owner->maxItemCharacters+=2;return strlen(text)*(3.25+owner->seed%8);}
double Surface::AverageCharWidth(int*){owner->Hit(13);if(owner->seed%19==0)owner->maxItemCharacters=37;return 4.75+owner->seed%9;}
int SystemMetricsForDpi(int,int d){active->Hit(16,d);return 17;}
struct Original:Model{PRectangle GetDesiredRect();};struct Owned:Model{PRectangle GetDesiredRect();};
#define ListBoxX Original
#include "notex_reference_listbox_measure.inc"
#undef ListBoxX
#define ListBoxX Owned
PRectangle ListBoxX::GetDesiredRect(){
#include "notex_listbox_measure_body.inc"
}
#undef ListBoxX
bool Compare(){size_t cases=0;for(int seed=0;seed<400;++seed)for(int fail=-1;fail<25;++fail){Original a;Owned b;for(Model*e:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){e->seed=seed;e->throwAt=fail;e->desiredVisibleRows=seed%18-2;e->maxItemCharacters=seed%35;e->technology=seed%4;e->position=PRectangle(-17.5,26.25,100,200);for(int i=0;i<seed%20;++i)e->lti.words.push_back(std::string((seed+i)%29,'a')+"\xe3\x81\x82");}bool fa=false,fb=false;PRectangle ra,rb;try{active=&a;ra=a.GetDesiredRect();}catch(...){fa=true;}try{active=&b;rb=b.GetDesiredRect();}catch(...){fb=true;}if(fa!=fb||!(ra==rb)||a.events!=b.events||a.maxCharWidth!=b.maxCharWidth||a.maxItemCharacters!=b.maxItemCharacters||a.lti.words!=b.lti.words){std::fprintf(stderr,"listbox measure mismatch seed=%d fail=%d events=%zu/%zu\n",seed,fail,a.events.size(),b.events.size());return false;}++cases;}
std::printf("PASS listbox measure: %zu measured-width/ceil/trunc/DPI/zero-row/reentry/surface-exception-lifetime cases\n",cases);return true;}
}
extern "C" bool notex_compare_listbox_measure_reference(){return NotexListboxMeasureReference::Compare();}

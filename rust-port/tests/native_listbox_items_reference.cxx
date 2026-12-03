#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
#include "notex_listbox_items_ffi.h"
namespace NotexListboxItemsReference {struct Model;}
void SendMessage(NotexListboxItemsReference::Model*,unsigned int,intptr_t,intptr_t);
namespace NotexListboxItemsReference {
struct Model;
struct Item {const char*text;int pixId;};
struct Storage {Model*owner;std::vector<char>words;std::vector<Item>data;void Clear();char*SetWords(const char*);void AllocItem(const char*,int);int Count()const{return static_cast<int>(data.size());}};
struct ListOptions {unsigned int options;};
namespace AutoCompleteOption {constexpr unsigned int FixedSize=1;}
bool FlagSet(unsigned int a,unsigned int b){return (a&b)!=0;}
constexpr unsigned int WS_BORDER=0x00800000,WS_THICKFRAME=0x00040000;
constexpr unsigned int LB_INITSTORAGE=0x1a8;
struct Model {Storage lti{this};Model*lb=this;int maxItemCharacters=0,selected=-1,seed=0,throwAt=-1;bool redraw=true;ListOptions options{};unsigned int frameStyle=WS_THICKFRAME;std::vector<std::tuple<int,int,std::string>>events;
void Hit(int op,int a=0,std::string text={}){events.emplace_back(op,a,std::move(text));if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("listbox fixture failure");}
void SetRedraw(bool on){Hit(0,on);redraw=on;if(seed%11==0)maxItemCharacters=77;}
void CentreItem(int n){Hit(12,n);if(seed%13==0)selected=-7;}
void OnSelChange(){Hit(14);if(seed%17==0)maxItemCharacters+=3;}
};
void Storage::Clear(){words.clear();data.clear();}
char*Storage::SetWords(const char*s){owner->Hit(3,0,s);words=std::vector<char>(s,s+strlen(s)+1);return words.data();}
void Storage::AllocItem(const char*s,int image){owner->Hit(4,image,s);data.push_back({s,image});}
void ListBox_ResetContent(Model*e){e->Hit(10);e->selected=-1;if(e->seed%7==0)e->maxItemCharacters=99;}
void ListBox_SetCurSel(Model*e,int n){e->Hit(13,n);e->selected=n;}
void ListBox_AddItemData(Model*e,intptr_t n){e->Hit(9,static_cast<int>(n));}
struct Original:Model {void AppendListItem(const char*,const char*);void SetList(const char*,char,char);void Clear()noexcept;void Select(int);void SetOptions(ListOptions);};
struct Owned:Model {void AppendListItem(const char*,const char*);void SetList(const char*,char,char);void Clear()noexcept;void Select(int);void SetOptions(ListOptions);};
#define ListBoxX Original
#include "notex_reference_listbox_items_append.inc"
#include "notex_reference_listbox_items_list.inc"
#include "notex_reference_listbox_items_clear.inc"
#include "notex_reference_listbox_items_select.inc"
#include "notex_reference_listbox_items_options.inc"
#undef ListBoxX
#define ListBoxX Owned
void ListBoxX::AppendListItem(const char*text,const char*numword){
#include "notex_listbox_items_append_body.inc"
}
void ListBoxX::SetList(const char*list,char separator,char typesep){
#include "notex_listbox_items_list_body.inc"
}
void ListBoxX::Clear()noexcept{
#include "notex_listbox_items_clear_body.inc"
}
void ListBoxX::Select(int n){
#include "notex_listbox_items_select_body.inc"
}
void ListBoxX::SetOptions(ListOptions options_){
#include "notex_listbox_items_options_body.inc"
}
#undef ListBoxX
// Callback uses ::SendMessage in the production namespace; a global forwarding
// declaration is supplied by the surrounding fixture below.
bool Equal(const Model&a,const Model&b){if(a.events!=b.events||a.maxItemCharacters!=b.maxItemCharacters||a.selected!=b.selected||a.redraw!=b.redraw||a.frameStyle!=b.frameStyle||a.options.options!=b.options.options||a.lti.words!=b.lti.words||a.lti.data.size()!=b.lti.data.size())return false;for(size_t i=0;i<a.lti.data.size();++i){const auto&x=a.lti.data[i];const auto&y=b.lti.data[i];if(x.pixId!=y.pixId||std::strcmp(x.text,y.text)!=0||x.text-a.lti.words.data()!=y.text-b.lti.words.data())return false;}return true;}
bool Compare(){size_t cases=0;const std::vector<std::string>inputs={"","a","a b ","one?1 two?2","a?1?2 b?-1","? ?0 ?- ?x ?A","a\n\r\tb","alpha|beta|","\xff?\x80 \xe3\x81\x82?42","?0000123",std::string("a\0b",3)};for(int seed=0;seed<200;++seed)for(const auto&input:inputs)for(int fail=-1;fail<16;++fail){Original a;Owned b;a.seed=b.seed=seed;a.throwAt=b.throwAt=fail;a.maxItemCharacters=b.maxItemCharacters=seed%8;const char separator=seed%3==0?'|':seed%3==1?' ':'?';const char typesep=seed%4==0?separator:'?';bool fa=false,fb=false;
// Clear is noexcept in the original: do not inject its SDK ResetContent event.
if(fail==2)continue;
try{a.SetList(input.c_str(),separator,typesep);}catch(...){fa=true;}
try{b.SetList(input.c_str(),separator,typesep);}catch(...){fb=true;}
if(fa!=fb||!Equal(a,b)){std::fprintf(stderr,"listbox items mismatch seed=%d fail=%d bytes=%zu caught=%d/%d events=%zu/%zu\n",seed,fail,input.size(),fa,fb,a.events.size(),b.events.size());return false;}++cases;
if(fa)continue;
a.throwAt=b.throwAt=-1;
a.Select(seed%23-5);
b.Select(seed%23-5);
a.SetOptions({static_cast<unsigned int>(seed)});
b.SetOptions({static_cast<unsigned int>(seed)});
if(!Equal(a,b))return false;
++cases;
}
for(size_t count=0;count<100;++count)for(size_t index=0;index<110;++index){std::vector<NotexListItem>data;for(size_t i=0;i<count;++i)data.push_back({"entry",static_cast<int>(i)});NotexListItem result{};const char*empty="";notex_listbox_get(data.data(),count,index,empty,&result);const auto expected=index<count?data[index]:NotexListItem{empty,-1};if(result.text!=expected.text||result.image!=expected.image)return false;++cases;}
std::printf("PASS listbox items: %zu empty/trailing/repeated-type/separator/ANSI/signed-numeric/allocation-throw/selection cases\n",cases);return true;}
}
void SendMessage(NotexListboxItemsReference::Model*e,unsigned int,intptr_t n,intptr_t){e->Hit(8,static_cast<int>(n));if(e->seed%19==0)e->maxItemCharacters=66;}
extern "C" bool notex_compare_listbox_items_reference(){return NotexListboxItemsReference::Compare();}

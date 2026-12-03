#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <vector>
#include "Position.h"
#include "Debugging.h"
#include "notex_editor_text_io_ffi.h"
namespace NotexEditorTextIoReference{
struct Model;struct Document{Model*owner;std::string bytes;std::vector<char>styles;bool readonly=false;Sci::Position styling=0;Sci::Position InsertString(Sci::Position,std::string_view);void StartStyling(Sci::Position);bool SetStyles(Sci::Position,const char*);char CharAt(Sci::Position);char StyleAtNoExcept(Sci::Position);Sci::Position Length();bool GetCharRange(char*,Sci::Position,Sci::Position);};
struct Model{struct{Sci::Position caret=0;Sci::Position MainCaret(){return caret;}}sel;Document document{this},*pdoc=&document;int seed=0,throwAt=-1;char*input=nullptr;size_t inputSize=0;std::vector<std::tuple<int,Sci::Position,Sci::Position,std::string>>events;
void Hit(int op,Sci::Position a=0,Sci::Position b=0,std::string bytes={}){events.emplace_back(op,a,b,std::move(bytes));if(static_cast<int>(events.size())==throwAt)throw std::runtime_error("injected styled-text failure");}
Sci::Position CurrentPosition(){return sel.MainCaret();}void SetEmptySelection(Sci::Position p){Hit(5,p);sel.caret=p;}
};
Sci::Position Document::InsertString(Sci::Position p,std::string_view text){owner->Hit(1,p,text.size(),std::string(text));if(owner->seed%5==0&&owner->input)for(size_t i=1;i<owner->inputSize;i+=2)owner->input[i]^=static_cast<char>(0x80);if(readonly)return 0;p=std::clamp<Sci::Position>(p,0,bytes.size());bytes.insert(p,text);styles.insert(styles.begin()+p,text.size(),0);if(owner->sel.caret>=p)owner->sel.caret+=text.size();return text.size();}
void Document::StartStyling(Sci::Position position){owner->Hit(2,position);styling=position;if(owner->seed%7==0)++owner->sel.caret;}
bool Document::SetStyles(Sci::Position length,const char*input){owner->Hit(3,length,0,std::string(input,length));for(Sci::Position i=0;i<length;++i)if(styling+i>=0&&styling+i<static_cast<Sci::Position>(styles.size()))styles[styling+i]=input[i];if(owner->seed%11==0)owner->sel.caret+=2;return true;}
char Document::CharAt(Sci::Position position){owner->Hit(0,position);return position>=0&&position<static_cast<Sci::Position>(bytes.size())?bytes[position]:0;}
char Document::StyleAtNoExcept(Sci::Position position){owner->Hit(1,position);return position>=0&&position<static_cast<Sci::Position>(styles.size())?styles[position]:0;}
Sci::Position Document::Length(){owner->Hit(10);return bytes.size();}
bool Document::GetCharRange(char*buffer,Sci::Position start,Sci::Position length){owner->Hit(11,start,length);if(start<0||length<0||start+length>static_cast<Sci::Position>(bytes.size()))return false;const auto half=length/2;std::copy_n(bytes.data()+start,static_cast<size_t>(half),buffer);owner->Hit(12,start,length);std::copy_n(bytes.data()+start+half,static_cast<size_t>(length-half),buffer+half);return true;}
struct OriginalEditor:Model{void AddStyledText(const char*,Sci::Position);Sci::Position GetStyledText(char*,Sci::Position,Sci::Position)const noexcept;Sci::Position GetTextRange(char*,Sci::Position,Sci::Position)const;};
struct OwnedEditor:Model{void AddStyledText(const char*,Sci::Position);Sci::Position GetStyledText(char*,Sci::Position,Sci::Position)const noexcept;Sci::Position GetTextRange(char*,Sci::Position,Sci::Position)const;};
#define Editor OriginalEditor
#include "notex_reference_editor_text_io_add.inc"
#include "notex_reference_editor_text_io_styled.inc"
#include "notex_reference_editor_text_io_range.inc"
#undef Editor
#define Editor OwnedEditor
void Editor::AddStyledText(const char*buffer,Sci::Position appendLength){
#include "notex_editor_text_io_add_body.inc"
}
Sci::Position Editor::GetStyledText(char*buffer,Sci::Position cpMin,Sci::Position cpMax)const noexcept{
#include "notex_editor_text_io_styled_body.inc"
}
Sci::Position Editor::GetTextRange(char*buffer,Sci::Position cpMin,Sci::Position cpMax)const{
#include "notex_editor_text_io_range_body.inc"
}
#undef Editor
bool Compare(){size_t cases=0;for(int seed=0;seed<320;++seed)for(int kind=0;kind<3;++kind)for(int fail=-1;fail<12;++fail){if(kind==1&&fail!=-1)continue;OriginalEditor a;OwnedEditor b;std::array<char,256>ia,ib;for(size_t i=0;i<ia.size();++i)ia[i]=ib[i]=static_cast<char>(seed*7+i);std::array<char,512>oa,ob;oa.fill('!');ob.fill('!');for(Model*m:{static_cast<Model*>(&a),static_cast<Model*>(&b)}){m->seed=seed;m->throwAt=fail;m->document.bytes=std::string("ab\0c\r\nXYZ\xff\xe3\x81\x82",13);m->document.styles.resize(m->document.bytes.size());for(size_t i=0;i<m->document.styles.size();++i)m->document.styles[i]=static_cast<char>(seed+i*17);m->document.readonly=seed%13==0;m->sel.caret=seed%(m->document.bytes.size()+1);m->inputSize=ia.size();}a.input=ia.data();b.input=ib.data();Sci::Position pa=-99,pb=-99;bool fa=false,fb=false;auto run=[&](auto&e,auto&input,auto&output){if(kind==0){const Sci::Position length=seed%17==0?-2:seed%19==0?-1:seed%129;e.AddStyledText(length<=1?nullptr:input.data(),length);return Sci::Position{0};}const Sci::Position start=seed%22-3,end=seed%5==0?-1:(seed*3)%25-3;if(kind==1)return e.GetStyledText(output.data()+128,start,end);return e.GetTextRange(output.data()+128,start,end);};try{pa=run(a,ia,oa);}catch(...){fa=true;}try{pb=run(b,ib,ob);}catch(...){fb=true;}
if(fa!=fb||pa!=pb||ia!=ib||oa!=ob||a.events!=b.events||a.document.bytes!=b.document.bytes||a.document.styles!=b.document.styles||a.document.styling!=b.document.styling||a.sel.caret!=b.sel.caret){std::fprintf(stderr,"editor text-io mismatch seed=%d kind=%d throw=%d failures=%d/%d result=%lld/%lld caret=%lld/%lld events=%zu/%zu\n",seed,kind,fail,fa,fb,static_cast<long long>(pa),static_cast<long long>(pb),static_cast<long long>(a.sel.caret),static_cast<long long>(b.sel.caret),a.events.size(),b.events.size());for(const auto&[op,x,y,text]:a.events)std::fprintf(stderr," A %d %lld %lld bytes=%zu\n",op,static_cast<long long>(x),static_cast<long long>(y),text.size());for(const auto&[op,x,y,text]:b.events)std::fprintf(stderr," B %d %lld %lld bytes=%zu\n",op,static_cast<long long>(x),static_cast<long long>(y),text.size());return false;}++cases;}
std::printf("PASS editor text-io: %zu alternating-byte/style/odd-length/NUL/negative-range/readOnly/reentrant-input/partial-throw cases\n",cases);return true;}
}
extern "C" bool notex_compare_editor_text_io_reference(){return NotexEditorTextIoReference::Compare();}

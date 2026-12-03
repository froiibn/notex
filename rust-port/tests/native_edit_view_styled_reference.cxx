#include <algorithm>
#include <climits>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
namespace PortStyled{
#include "notex_styled_text_header_adapter.inc"
#include "edit_view_styled_fixture.inc"
#include "../engine/scintilla_edit_view_styled_native.inc"
#include "../engine/scintilla_edit_view_styled_methods.inc"
using Scintilla::Internal::WidestLineWidth;using Scintilla::Internal::DrawStyledText;
}
namespace OriginalStyled{
#include "notex_reference_styled_text_header.inc"
#include "edit_view_styled_fixture.inc"
#include "notex_reference_edit_view_styled.inc"
}
namespace{
template<typename A,typename B>bool Same(const A&a,const B&b){if(a.events.size()!=b.events.size())return false;for(size_t i=0;i<a.events.size();++i){const auto &x=a.events[i];const auto &y=b.events[i];if(x.operation!=y.operation||x.font!=y.font||x.phase!=y.phase||x.rectangle.left!=y.rectangle.left||x.rectangle.top!=y.rectangle.top||x.rectangle.right!=y.rectangle.right||x.rectangle.bottom!=y.rectangle.bottom||x.y!=y.y||x.text!=y.text){std::fprintf(stderr,"styled event %zu op%d/%d font%d/%d\n",i,x.operation,y.operation,x.font,y.font);return false;}}return true;}
bool Headers(){std::string text="ab\nc\n";std::vector<unsigned char>styles{1,4,9,0,17};for(size_t length=0;length<=text.length();++length)for(size_t start:{size_t(0),size_t(1),size_t(2),size_t(3),size_t(4),size_t(5),size_t(6),SIZE_MAX})for(bool multiple:{false,true}){PortStyled::StyledText a(length,text.data(),multiple,37,styles.data());OriginalStyled::StyledText b(length,text.data(),multiple,37,styles.data());if(a.LineLength(start)!=b.LineLength(start)||a.AsView()!=b.AsView())return false;for(size_t i=0;i<styles.size();++i)if(a.StyleAt(i)!=b.StyleAt(i))return false;}return true;}
bool Policies(){for(const std::string& text:std::vector<std::string>{"","\n","a","ab\ncd\n","\n\n\n","aAA_bcc_\r\n",std::string(300,'q')})for(bool multiple:{false,true})for(int offset:{0,3,17})for(int seed=0;seed<7;++seed){std::vector<unsigned char>styles(text.length());for(size_t i=0;i<styles.size();++i)styles[i]=static_cast<unsigned char>((i/(seed+1)+seed)%8);PortStyled::Trace first;OriginalStyled::Trace second;PortStyled::Surface a(first);OriginalStyled::Surface b(second);PortStyled::ViewStyle av;OriginalStyled::ViewStyle bv;PortStyled::StyledText at(text.length(),text.data(),multiple,3,styles.data());OriginalStyled::StyledText bt(text.length(),text.data(),multiple,3,styles.data());if(PortStyled::WidestLineWidth(&a,av,offset,at)!=OriginalStyled::WidestLineWidth(&b,bv,offset,bt)||!Same(first,second))return false;for(size_t start=0;start<=text.length();++start){const size_t length=text.length()-start;for(int phase:{0,1,4,5}){first.events.clear();second.events.clear();PortStyled::DrawStyledText(&a,av,offset,PortStyled::PRectangle(3.75,2.25,301,20),at,start,length,static_cast<PortStyled::DrawPhase>(phase));OriginalStyled::DrawStyledText(&b,bv,offset,OriginalStyled::PRectangle(3.75,2.25,301,20),bt,start,length,static_cast<OriginalStyled::DrawPhase>(phase));if(!Same(first,second))return false;}}}return true;}
struct PortMutation{PortStyled::ViewStyle *view;PortStyled::StyledText *text;std::vector<unsigned char>*styles;};struct OriginalMutation{OriginalStyled::ViewStyle *view;OriginalStyled::StyledText *text;std::vector<unsigned char>*styles;};
template<typename Context>void Change(void *opaque){auto &c=*static_cast<Context *>(opaque);c.view->maxAscent=18;c.view->styles[5].font->identity=99;(*c.styles)[3]=7;c.text->length=4;}
bool FailuresAndMutation(){for(int fail=-1;fail<32;++fail){std::string text="abcdef\ngh";std::vector<unsigned char>as{1,1,5,5,1,5,1,2,2},bs=as;PortStyled::Trace first;OriginalStyled::Trace second;PortStyled::Surface a(first);OriginalStyled::Surface b(second);PortStyled::ViewStyle av;OriginalStyled::ViewStyle bv;PortStyled::StyledText at(text.length(),text.data(),true,3,as.data());OriginalStyled::StyledText bt(text.length(),text.data(),true,3,bs.data());PortMutation ac{&av,&at,&as};OriginalMutation bc{&bv,&bt,&bs};first.onWidth=Change<PortMutation>;second.onWidth=Change<OriginalMutation>;first.context=&ac;second.context=&bc;first.fail=second.fail=fail;bool ae=false,be=false;try{PortStyled::DrawStyledText(&a,av,0,PortStyled::PRectangle(0,0,100,20),at,0,6,PortStyled::DrawPhase::text);}catch(const std::runtime_error&){ae=true;}try{OriginalStyled::DrawStyledText(&b,bv,0,OriginalStyled::PRectangle(0,0,100,20),bt,0,6,OriginalStyled::DrawPhase::text);}catch(const std::runtime_error&){be=true;}if(ae!=be||!Same(first,second))return false;}return true;}
bool MaximumWidths(){for(int prior:{0,1,17,INT_MAX})for(double width:{-123.75,0.,0.1,17.99,2147483647.,1e30}){PortStyled::EditView a;OriginalStyled::EditView b;a.lineWidthMaxSeen=b.lineWidthMaxSeen=prior;a.UpdateMaxWidth(width);b.UpdateMaxWidth(width);if(a.lineWidthMaxSeen!=b.lineWidthMaxSeen)return false;}return true;}
}
extern "C" bool notex_compare_edit_view_styled_reference(){if(!Headers()||!Policies()||!FailuresAndMutation()||!MaximumWidths())return false;std::puts("PASS original StyledText header and EditView segmentation, styled drawing, max width, mutation and exceptions");return true;}



#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <memory>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "ScintillaMessages.h"
#include "Geometry.h"
#include "UniConversion.h"
namespace PortStyleMessages{
#include "editor_style_messages_fixture.inc"
#include "notex_editor_style_messages_ffi.h"
#include "notex_editor_style_messages_methods.inc"
}
namespace OriginalStyleMessages{
#include "editor_style_messages_fixture.inc"
#include "notex_reference_editor_style_messages.inc"
}
namespace{
using Scintilla::Message;
constexpr Message setters[]={Message::StyleSetFore,Message::StyleSetBack,Message::StyleSetBold,Message::StyleSetWeight,Message::StyleSetStretch,Message::StyleSetItalic,Message::StyleSetEOLFilled,Message::StyleSetSize,Message::StyleSetSizeFractional,Message::StyleSetFont,Message::StyleSetUnderline,Message::StyleSetCase,Message::StyleSetCharacterSet,Message::StyleSetVisible,Message::StyleSetInvisibleRepresentation,Message::StyleSetChangeable,Message::StyleSetHotSpot,Message::StyleSetCheckMonospaced,static_cast<Message>(0)};
constexpr Message getters[]={Message::StyleGetFore,Message::StyleGetBack,Message::StyleGetBold,Message::StyleGetWeight,Message::StyleGetStretch,Message::StyleGetItalic,Message::StyleGetEOLFilled,Message::StyleGetSize,Message::StyleGetSizeFractional,Message::StyleGetFont,Message::StyleGetUnderline,Message::StyleGetCase,Message::StyleGetCharacterSet,Message::StyleGetVisible,Message::StyleGetInvisibleRepresentation,Message::StyleGetChangeable,Message::StyleGetHotSpot,Message::StyleGetCheckMonospaced,static_cast<Message>(0)};
template<typename A,typename B>bool Same(A&a,B&b){if(a.trace.events.size()!=b.trace.events.size()||a.redraws!=b.redraws||a.document.folder!=b.document.folder||a.vs.styles.size()!=b.vs.styles.size())return false;for(size_t i=0;i<a.trace.events.size();++i){const auto&x=a.trace.events[i];const auto&y=b.trace.events[i];if(x.op!=y.op||x.index!=y.index||x.text!=y.text)return false;}for(size_t i=0;i<a.vs.styles.size();++i){const auto&x=a.vs.styles[i];const auto&y=b.vs.styles[i];if(x.fore!=y.fore||x.back!=y.back||x.weight!=y.weight||x.stretch!=y.stretch||x.italic!=y.italic||x.eolFilled!=y.eolFilled||x.size!=y.size||x.underline!=y.underline||static_cast<int>(x.caseForce)!=static_cast<int>(y.caseForce)||x.characterSet!=y.characterSet||x.visible!=y.visible||x.changeable!=y.changeable||x.hotspot!=y.hotspot||x.checkMonospaced!=y.checkMonospaced||std::memcmp(x.invisibleRepresentation,y.invisibleRepresentation,5)!=0||std::string(x.fontName?x.fontName:"")!=std::string(y.fontName?y.fontName:""))return false;}return true;}
bool Scalars(){for(auto message:setters)for(size_t index:{size_t(0),size_t(31),size_t(97)})for(intptr_t value:{INTPTR_MIN,intptr_t(-1234),intptr_t(-1),intptr_t(0),intptr_t(1),intptr_t(300),intptr_t(0x12345678),INTPTR_MAX}){if(message==Message::StyleSetInvisibleRepresentation)continue;const auto argument=message==Message::StyleSetFont?(value==0?0:reinterpret_cast<intptr_t>("font-name")):value;PortStyleMessages::Editor a;OriginalStyleMessages::Editor b;a.StyleSetMessage(message,index,argument);b.StyleSetMessage(message,index,argument);if(!Same(a,b)){std::fprintf(stderr,"style scalar%d/%zu/%td\n",static_cast<int>(message),index,value);return false;}for(auto get:getters){char first[64]{},last[64]{};const auto x=a.StyleGetMessage(get,index,reinterpret_cast<intptr_t>(first)),y=b.StyleGetMessage(get,index,reinterpret_cast<intptr_t>(last));if(x!=y||std::strcmp(first,last)||!Same(a,b)){std::fprintf(stderr,"style getter%d\n",static_cast<int>(get));return false;}}}return true;}
bool Representations(){for(unsigned lead=0;lead<256;++lead)for(unsigned trail:{0u,0x20u,0x7fu,0x80u,0x9fu,0xbfu,0xffu})for(size_t index:{size_t(0),size_t(97)}){const char text[]={static_cast<char>(lead),static_cast<char>(trail),static_cast<char>(0x80),static_cast<char>(0x80),0};PortStyleMessages::Editor a;OriginalStyleMessages::Editor b;a.StyleSetMessage(Message::StyleSetInvisibleRepresentation,index,reinterpret_cast<intptr_t>(text));b.StyleSetMessage(Message::StyleSetInvisibleRepresentation,index,reinterpret_cast<intptr_t>(text));if(!Same(a,b)){std::fprintf(stderr,"style representation%x/%x\n",lead,trail);return false;}}return true;}
bool Failures(){for(auto message:setters)for(int fail=1;fail<=4;++fail){PortStyleMessages::Editor a;OriginalStyleMessages::Editor b;a.trace.fail=b.trace.fail=fail;bool at=false,bt=false;const intptr_t value=message==Message::StyleSetFont||message==Message::StyleSetInvisibleRepresentation?reinterpret_cast<intptr_t>("A"):543;try{a.StyleSetMessage(message,97,value);}catch(const std::runtime_error&){at=true;}try{b.StyleSetMessage(message,97,value);}catch(const std::runtime_error&){bt=true;}if(at!=bt||!Same(a,b))return false;}return true;}
}
extern "C" bool notex_compare_editor_style_messages_reference(){if(!Scalars()||!Representations()||!Failures())return false;std::puts("PASS original complete Editor style get/set protocol, scalar width/case/font/colour policy and all UTF8 representation lead bytes plus failures");return true;}

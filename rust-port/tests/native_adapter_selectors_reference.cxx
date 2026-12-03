#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <stdexcept>
#include <vector>
extern "C" uintptr_t notex_case_converter_pointer(int,uintptr_t,uintptr_t,uintptr_t)noexcept;
extern "C" size_t notex_case_string_capacity(size_t,size_t)noexcept;
extern "C" bool notex_case_unicode_single_byte(size_t,size_t)noexcept;
extern "C" bool notex_selection_drop_allowed(size_t,size_t)noexcept;
extern "C" size_t notex_selection_drop_main(size_t,size_t,size_t)noexcept;
extern "C" size_t notex_scintilla_fold_bytes(const char*,char*,size_t,const char*,size_t)noexcept;
namespace NotexAdapterSelectorFixture{
enum class CaseConversion{fold,upper,lower};
struct ICaseConverter{int id=0;bool throwing=false;size_t calls=0;size_t CaseConvertString(char*dest,size_t cap,const char*src,size_t len){++calls;if(throwing)throw std::runtime_error("converter fault");if(cap)dest[0]=static_cast<char>(src&&len?src[0]^0x5a:7);return len+3;}};
#define NOTEX_SELECTOR_TYPES \
ICaseConverter fold,upper,lower; \
struct Selection{std::vector<int>ranges;size_t mainRange;void DropSelection(size_t)noexcept;}; \
struct CaseFolderUnicode{char mapping[256];ICaseConverter*converter;size_t Fold(char*,size_t,const char*,size_t);};
namespace Original{
NOTEX_SELECTOR_TYPES
constexpr unsigned char IndexFromChar(char ch){return static_cast<unsigned char>(ch);}
#include "notex_reference_case_converter_selector.inc"
#include "notex_reference_byte_unicode_selector.inc"
#include "notex_reference_selection_drop_selector.inc"
}
namespace Port{
NOTEX_SELECTOR_TYPES
#include "notex_case_converter_selector.inc"
#include "notex_byte_unicode_selector.inc"
#include "notex_selection_drop_selector.inc"
}
#undef NOTEX_SELECTOR_TYPES
extern "C" bool notex_compare_adapter_selectors_reference(){
 size_t cases=0;
 for(int value=-4096;value<4096;++value){const auto a=Original::ConverterFor(static_cast<CaseConversion>(value));const auto b=Port::ConverterFor(static_cast<CaseConversion>(value));const auto idA=a==&Original::fold?0:a==&Original::upper?1:a==&Original::lower?2:3;const auto idB=b==&Port::fold?0:b==&Port::upper?1:b==&Port::lower?2:3;if(idA!=idB)return false;++cases;}
 for(size_t count=0;count<64;++count)for(size_t main=0;main<count+3;++main)for(size_t remove=0;remove<count+3;++remove){
  Original::Selection a{{},main};Port::Selection b{{},main};for(size_t i=0;i<count;++i){a.ranges.push_back(static_cast<int>(i));b.ranges.push_back(static_cast<int>(i));}a.DropSelection(remove);b.DropSelection(remove);if(a.ranges!=b.ranges||a.mainRange!=b.mainRange)return false;++cases;
 }
 for(size_t len=0;len<4;++len)for(size_t cap=0;cap<5;++cap)for(unsigned ch=0;ch<256;++ch)for(bool throwing:{false,true}){
  ICaseConverter ac,bc;ac.throwing=bc.throwing=throwing;
  Original::CaseFolderUnicode a{};Port::CaseFolderUnicode b{};a.converter=&ac;b.converter=&bc;for(int i=0;i<256;++i)a.mapping[i]=b.mapping[i]=static_cast<char>(255-i);
  char input[4]={static_cast<char>(ch),'x','y','z'};std::array<char,8> ao{},bo{};size_t ar=0,br=0;bool ae=false,be=false;
  try{ar=a.Fold(ao.data(),cap,input,len);}catch(const std::runtime_error&){ae=true;}try{br=b.Fold(bo.data(),cap,input,len);}catch(const std::runtime_error&){be=true;}
  if(ar!=br||ae!=be||ao!=bo||ac.calls!=bc.calls)return false;
  ++cases;
 }
 for(size_t length:{size_t(0),size_t(1),size_t(1024),SIZE_MAX/3,SIZE_MAX})if(notex_case_string_capacity(length,3)!=length*3)return false;
 std::printf("Adapter selector original differential passed: %zu cases\n",cases);return true;
}
}

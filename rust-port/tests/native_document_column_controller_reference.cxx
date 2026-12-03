#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>
#include <tuple>
#include <vector>
#include "../engine/scintilla_document_columns.h"
namespace NotexDocumentColumnControllerFixture {
struct Buffer{std::string bytes;Sci::Position base;mutable std::vector<std::pair<Sci::Position,Sci::Position>> calls;void GetCharRange(char *out,Sci::Position position,Sci::Position count)const{calls.emplace_back(position,count);for(Sci::Position i=0;i<count;++i)out[i]=bytes[static_cast<size_t>(position-base+i)];}};
namespace Original{using ::NotexDocumentColumns::notex_document_columns;
#include "notex_reference_document_column_controller.inc"
}
namespace Port{
#include "notex_document_column_controller_adapter.inc"
}
extern "C" bool notex_compare_document_column_controller_reference(){size_t cases=0;uint32_t random=17;
 for(size_t size:{size_t(0),size_t(1),size_t(31),size_t(4095),size_t(4096),size_t(4097),size_t(8191),size_t(12345)})for(int pattern=0;pattern<8;++pattern){Buffer a,b;a.bytes.resize(size);for(size_t i=0;i<size;++i){random=random*1664525+1013904223;switch(pattern){case 0:a.bytes[i]='x';break;case 1:a.bytes[i]=i%7==0?'\t':'x';break;case 2:a.bytes[i]=i==4094?'\r':'x';break;case 3:a.bytes[i]=static_cast<char>(random>>24);break;case 4:a.bytes[i]="\xe2\x82\xac"[i%3];break;case 5:a.bytes[i]="\xf0\x9f\x92\xa9"[i%4];break;case 6:a.bytes[i]="\x82\xa0"[i%2];break;case 7:a.bytes[i]=i%17==0?'\n':' ';break;}}b.bytes=a.bytes;
 for(Sci::Position base:{Sci::Position(0),Sci::Position(1)<<35})for(int page:{0,65001,932,936,949,950,1361,1252})for(Sci::Position tab:{Sci::Position(-1),Sci::Position(0),Sci::Position(1),Sci::Position(8)})for(Sci::Position goal:{Sci::Position(-1),Sci::Position(0),Sci::Position(1),Sci::Position(7),Sci::Position(4096),Sci::Position(16000)})for(size_t trim:{size_t(0),size/2,size}){a.base=b.base=base;a.calls.clear();b.calls.clear();const auto x=Original::ScanLine(a,page,base,base+trim,base+size,tab,goal),y=Port::ScanLine(b,page,base,base+trim,base+size,tab,goal);if(x!=y||a.calls!=b.calls){std::fprintf(stderr,"column controller size=%zu pattern=%d page=%d tab=%lld goal=%lld trim=%zu\n",size,pattern,page,(long long)tab,(long long)goal,trim);return false;}++cases;}}
 std::printf("Document column-window controller differential passed: %zu cases\n",cases);return true;}
}

#define NOMINMAX
#include <windows.h>
#include <algorithm>
#include <array>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <memory>
#include <stdexcept>
#include <string>
#include <string_view>
#include <tuple>
#include <utility>
#include <vector>
#define Scintilla NotexReferenceScintilla
#include "../../scintilla/src/DBCS.h"
#include "../../scintilla/src/UniConversion.h"
#undef Scintilla
namespace NotexWindowsFoldFixture{
using namespace NotexReferenceScintilla::Internal;
constexpr int CpUtf8=65001,highByteFirst=128,highByteLast=255,minTrailByte=48;constexpr unsigned int safeFoldingSize=20;
using Event=std::tuple<int,int,int,int>;
std::function<void(int,int,int,int)> event;int flags=0;FoldMap mapStorage{};bool cached=false;
int WideCharLenFromMultiByte(UINT page,std::string_view text){event(0,page,static_cast<unsigned char>(text[0]),text.size()>1?static_cast<unsigned char>(text[1]):0);if(flags&1)return 0;return ::MultiByteToWideChar(page,0,text.data(),static_cast<int>(text.size()),nullptr,0);}
int WideCharFromMultiByte(UINT page,std::string_view text,wchar_t *out,size_t capacity){event(1,page,static_cast<unsigned char>(text[0]),text.size()>1?static_cast<unsigned char>(text[1]):0);if(flags&1)return 0;return ::MultiByteToWideChar(page,0,text.data(),static_cast<int>(text.size()),out,static_cast<int>(capacity));}
int MultiByteFromWideChar(UINT page,std::wstring_view text,char *out,size_t capacity){event(2,page,text.size(),text.empty()?0:text[0]);if(flags&2)return 0;return ::WideCharToMultiByte(page,0,text.data(),static_cast<int>(text.size()),out,static_cast<int>(capacity),nullptr,nullptr);}
enum class CaseConversion{fold};const char *CaseConvert(int point,CaseConversion){event(3,point,0,0);static const char *values[]={nullptr,"x","xx","\xe3\x81\x82","\xe4\xb8\x80","\xc3\x84"};return values[static_cast<unsigned int>(point)%6];}
FoldMap *DBCSCreateFoldMap(int page){event(4,page,0,0);cached=true;return &mapStorage;}const FoldMap *DBCSGetFoldMap(int page){event(5,page,0,0);return cached?&mapStorage:nullptr;}
struct CaseFolder{int kind;explicit CaseFolder(int k):kind(k){}virtual~CaseFolder()=default;virtual size_t Fold(char *,size_t,const char *,size_t){return 0;}};
struct CaseFolderTable:CaseFolder{std::array<char,256> mapping{};CaseFolderTable():CaseFolder(2){event(6,0,0,0);for(size_t i=0;i<mapping.size();++i)mapping[i]=static_cast<char>(i);}~CaseFolderTable(){event(7,0,0,0);}void SetTranslation(char from,char to){event(8,static_cast<unsigned char>(from),static_cast<unsigned char>(to),0);mapping[static_cast<unsigned char>(from)]=to;}};
struct CaseFolderUnicode:CaseFolder{CaseFolderUnicode():CaseFolder(1){event(9,0,0,0);}~CaseFolderUnicode(){event(10,0,0,0);}};
struct Base{struct Doc{int dbcsCodePage=0;}document;Doc *pdoc=&document;UINT page=0;UINT CodePageOfDocument()const{event(11,page,0,0);return page;}};
#define DECLARE_FOLD struct ScintillaWin:Base{std::unique_ptr<CaseFolder> CaseFolderForEncoding();};
namespace Original{DECLARE_FOLD
#include "notex_reference_windows_fold.inc"
}
namespace Port{DECLARE_FOLD
#include "notex_windows_fold_adapter.inc"
}
struct Result{std::vector<Event> events;std::string error;std::array<unsigned char,65536> map;std::array<char,256> translations{};int kind=0;bool operator==(const Result &b)const{return events==b.events&&error==b.error&&map==b.map&&translations==b.translations&&kind==b.kind;}};
template<class D>Result Run(int mode,int page,int dbcs,int mask,int fault){Result r;flags=mask;cached=mask&4;for(size_t i=0;i<mapStorage.size();++i)mapStorage[i]={static_cast<char>((i%255)+1),static_cast<char>(((i+17)%255)+1)};int count=0;event=[&](int op,int a,int b,int c){r.events.emplace_back(op,a,b,c);if(op!=7&&op!=10&&count++==fault)throw std::runtime_error("fold operation");};
 try{if(mode==0){if constexpr(std::is_same_v<D,Original::ScintillaWin>)Original::CreateFoldMap(page,&mapStorage);else Port::CreateFoldMap(page,&mapStorage);}else{D d;d.page=page;d.document.dbcsCodePage=dbcs;auto folder=d.CaseFolderForEncoding();r.kind=folder->kind;if(auto table=dynamic_cast<CaseFolderTable *>(folder.get()))r.translations=table->mapping;}}
 catch(const std::exception &e){r.error=e.what();}std::copy_n(reinterpret_cast<const unsigned char *>(mapStorage.data()),r.map.size(),r.map.begin());return r;
}
extern "C" bool notex_compare_windows_fold_reference(){size_t cases=0;
 for(int mode=0;mode<2;++mode)for(int page:{0,932,936,949,950,1361,1252,65001})for(int dbcs:{0,932,-1})for(int mask=0;mask<8;++mask)for(int fault:{-1,0,1,2,3,4,8,19}){if(!(Run<Original::ScintillaWin>(mode,page,dbcs,mask,fault)==Run<Port::ScintillaWin>(mode,page,dbcs,mask,fault))){std::fprintf(stderr,"fold controller mismatch %d %d %d %d %d\n",mode,page,dbcs,mask,fault);return false;}++cases;}
 event=[](int,int,int,int){};cached=true;for(size_t i=0;i<mapStorage.size();++i)mapStorage[i]={static_cast<char>((i%255)+1),static_cast<char>(((i+17)%255)+1)};
 for(int page:{0,932,936,949,950,1361,1252,65001}){Original::CaseFolderDBCS a(page);Port::CaseFolderDBCS b(page);for(size_t i=0;i<256;++i)a.SetTranslation(static_cast<char>(i),static_cast<char>(255-i)),b.SetTranslation(static_cast<char>(i),static_cast<char>(255-i));
  for(unsigned int pair=0;pair<65536;++pair)for(size_t length:{size_t(0),size_t(1),size_t(2),size_t(4)}){const std::array<char,4> bytes={static_cast<char>(pair>>8),static_cast<char>(pair),static_cast<char>(0x82),static_cast<char>(0xa0)};std::array<char,8>x,y;x.fill(char(0xa7));y=x;const auto ax=a.Fold(x.data(),x.size(),bytes.data(),length),by=b.Fold(y.data(),y.size(),bytes.data(),length);if(ax!=by||x!=y)return false;x.fill(char(0xa7));y=x;std::copy(bytes.begin(),bytes.end(),x.begin());std::copy(bytes.begin(),bytes.end(),y.begin());if(a.Fold(x.data(),x.size(),x.data(),length)!=b.Fold(y.data(),y.size(),y.data(),length)||x!=y)return false;++cases;}
 }
 std::printf("Windows DBCS/single-byte folding original differential passed: %zu cases\n",cases);return true;}
}

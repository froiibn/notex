using namespace Scintilla::Internal;
constexpr size_t stackBufferLength=256;
struct DWRITE_CLUSTER_METRICS{float width;unsigned short length;};
struct IDWriteTextFormat{};
struct TextPositions{double*buffer;};
struct TextWide{wchar_t*buffer;int tlen;std::wstring_view AsView()const{return {buffer,static_cast<size_t>(tlen)};}};
namespace ClusterTrace{inline std::vector<DWRITE_CLUSTER_METRICS>metrics;inline std::vector<int>events;inline int failure=0;}
struct MockLayout{
 HRESULT GetClusterMetrics(DWRITE_CLUSTER_METRICS*out,int capacity,UINT32*count){ClusterTrace::events.push_back(3);if(ClusterTrace::failure==4)throw std::runtime_error("cluster SDK failure");*count=static_cast<UINT32>(ClusterTrace::metrics.size());if(ClusterTrace::failure==2)return E_INVALIDARG;std::copy(ClusterTrace::metrics.begin(),ClusterTrace::metrics.end(),out);return S_OK;}
};
struct TextLayout{
 MockLayout*pointer=nullptr;TextLayout()=default;explicit TextLayout(MockLayout*p):pointer(p){};TextLayout(TextLayout&&other):pointer(other.pointer){other.pointer=nullptr;}TextLayout&operator=(TextLayout&&other){pointer=other.pointer;other.pointer=nullptr;return *this;}
 ~TextLayout(){if(pointer)ClusterTrace::events.push_back(100+std::uncaught_exceptions());}operator bool()const{return pointer!=nullptr;}MockLayout*operator->()const{return pointer;}
};
inline TextLayout LayoutCreate(std::wstring_view text,IDWriteTextFormat*){ClusterTrace::events.push_back(1);if(ClusterTrace::failure==5)throw std::runtime_error("layout SDK failure");static MockLayout layout;return TextLayout(ClusterTrace::failure==1?nullptr:&layout);}
template<class T,size_t stack>struct VarBuffer{std::vector<T>owner;T*buffer;explicit VarBuffer(size_t count){ClusterTrace::events.push_back(2);if(ClusterTrace::failure==3)throw std::bad_alloc();owner.resize(count);buffer=owner.data();}~VarBuffer(){ClusterTrace::events.push_back(200+std::uncaught_exceptions());}};

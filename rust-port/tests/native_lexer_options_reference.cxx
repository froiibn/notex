// Real member bindings compared with the untouched upstream OptionSet template.
#include <array>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <map>
#include <new>
#include <string>
#include <string_view>
#include <utility>
#include <vector>
#include "Scintilla.h"
#include "OptionSet.h"
#undef OPTIONSET_H
#define Lexilla NotexReferenceOptions
#include "../../lexilla/lexlib/OptionSet.h"
#undef Lexilla

extern "C" size_t notex_options_live_count();

#ifdef NOTEX_OPTION_ALLOCATION_TEST
static int failAllocation=-1;
void *operator new(size_t length) {
    if(failAllocation==0) { failAllocation=-1; throw std::bad_alloc(); }
    if(failAllocation>0) --failAllocation;
    if(void *value=std::malloc(length ? length : 1)) return value;
    throw std::bad_alloc();
}
void operator delete(void *value) noexcept { std::free(value); }
void operator delete(void *value,size_t) noexcept { std::free(value); }
#endif

namespace {
enum class Mode : int { zero=0, one=1, other=7 };
struct Prefix { long long padding[4]{1,2,3,4}; };
struct Fields { bool flag=true; int number=17; };
struct Options : Prefix, Fields { bool second=false; int other=-4; std::string string="initial"; Mode mode=Mode::other; };
struct VirtualBase { virtual ~VirtualBase()=default; long long padding[3]{}; };
struct VirtualOptions : virtual VirtualBase { bool flag=false; int number=8; std::string string="virtual"; Mode mode=Mode::zero; };

bool Text(const char *a,const char *b) { return !a || !b ? a==b : std::strcmp(a,b)==0; }
template <typename Set,typename T> void Define(Set &set) {
    set.DefineProperty("flag",static_cast<bool T::*>(&T::flag),"boolean description");
    set.DefineProperty("number",static_cast<int T::*>(&T::number),"integer description");
    set.DefineProperty("string",&T::string,std::string_view("한글\0trailing",14));
    set.DefineProperty("mode",&T::mode,"enumerated integer");
}
template <typename T> bool Snapshot(const Lexilla::OptionSet<T> &port,const NotexReferenceOptions::OptionSet<T> &original) {
    if(!Text(port.PropertyNames(),original.PropertyNames()) || !Text(port.DescribeWordListSets(),original.DescribeWordListSets())) return false;
    for(const char *name : {"","missing","flag","number","string","mode","duplicate","한글"}) {
        if(port.PropertyType(name)!=original.PropertyType(name) || !Text(port.DescribeProperty(name),original.DescribeProperty(name)) ||
            !Text(port.PropertyGet(name),original.PropertyGet(name))) return false;
    }
    return true;
}
template <typename T> bool FieldsEqual(const T &a,const T &b) {
    return a.flag==b.flag && a.number==b.number && a.string==b.string && a.mode==b.mode;
}
template <typename T> bool TypesAndCopies() {
    static_assert(sizeof(Lexilla::OptionSet<T>)==sizeof(NotexReferenceOptions::OptionSet<T>));
    static_assert(alignof(Lexilla::OptionSet<T>)==alignof(NotexReferenceOptions::OptionSet<T>));
    Lexilla::OptionSet<T> port; NotexReferenceOptions::OptionSet<T> original;
    T a,b;
    if(!Snapshot(port,original)) return false;
    Define<decltype(port),T>(port); Define<decltype(original),T>(original);
    if(!Snapshot(port,original) || !Text(port.PropertyGet("flag"),"")) return false;
    std::vector<std::string> values={"","0","1","2","-1","-0","+42suffix","  \t-73.5","\v\f\r\n12suffix",
        "True","false","--5","+ 4","2147483647","2147483648","-2147483649","999999999999999999999999999999999999",
        "한글",std::string("123\0ignored",11),std::string(2048,'q')};
    for(const char *name : {"flag","number","string","mode","missing"}) for(const auto &value : values) {
        if(port.PropertySet(&a,name,value.c_str())!=original.PropertySet(&b,name,value.c_str()) || !FieldsEqual(a,b) || !Snapshot(port,original)) return false;
        if(port.PropertySet(&a,name,value.c_str())!=original.PropertySet(&b,name,value.c_str()) || !FieldsEqual(a,b) || !Snapshot(port,original)) return false;
    }
    // Text changes even when its parsed boolean/integer is unchanged.
    port.PropertySet(&a,"flag","1"); original.PropertySet(&b,"flag","1");
    if(port.PropertySet(&a,"flag","002") || original.PropertySet(&b,"flag","002") || !Text(port.PropertyGet("flag"),"002")) return false;
    a.string=b.string=std::string("a\0b",3);
    if(!port.PropertySet(&a,"string","a") || !original.PropertySet(&b,"string","a") || !FieldsEqual(a,b)) return false;
    // Cross-property and direct getter inputs remain valid throughout copying.
    port.PropertySet(&a,"string",port.PropertyGet("flag")); original.PropertySet(&b,"string",original.PropertyGet("flag"));
    if(port.PropertySet(&a,"string",port.PropertyGet("string")) || original.PropertySet(&b,"string",original.PropertyGet("string"))) return false;
    if(!Snapshot(port,original) || !FieldsEqual(a,b)) return false;
    auto portCopy=port; auto originalCopy=original;
    if(!Snapshot(portCopy,originalCopy)) return false;
    portCopy.PropertySet(&a,"number","19"); originalCopy.PropertySet(&b,"number","19");
    if(!Snapshot(portCopy,originalCopy) || !Snapshot(port,original)) return false;
    Lexilla::OptionSet<T> portAssigned; NotexReferenceOptions::OptionSet<T> originalAssigned;
    portAssigned=portCopy; originalAssigned=originalCopy;
    portAssigned=portAssigned; originalAssigned=originalAssigned;
    if(!Snapshot(portAssigned,originalAssigned)) return false;
    auto portMoved=std::move(portAssigned); auto originalMoved=std::move(originalAssigned);
    if(!Snapshot(portMoved,originalMoved) || !Snapshot(portAssigned,originalAssigned)) return false;
    std::swap(portMoved,portCopy); std::swap(originalMoved,originalCopy);
    return Snapshot(portMoved,originalMoved) && Snapshot(portCopy,originalCopy);
}
bool DefinitionsAndLifetime() {
    Lexilla::OptionSet<Options> port; NotexReferenceOptions::OptionSet<Options> original;
    Options a,b;
    for(const char *name : {"","duplicate","","duplicate","한글","number"}) {
        port.DefineProperty(name,&Options::number,"first"); original.DefineProperty(name,&Options::number,"first");
        if(!Snapshot(port,original)) return false;
    }
    port.PropertySet(&a,"duplicate","41"); original.PropertySet(&b,"duplicate","41");
    port.DefineProperty("duplicate",&Options::second,"replacement"); original.DefineProperty("duplicate",&Options::second,"replacement");
    if(!Snapshot(port,original) || port.PropertyType("duplicate")!=SC_TYPE_BOOLEAN || !Text(port.PropertyGet("duplicate"),"")) return false;
    if(port.PropertySet(&a,"duplicate","4")!=original.PropertySet(&b,"duplicate","4") || a.second!=b.second) return false;
    port.DefineProperty("stable",&Options::string,"stable description"); original.DefineProperty("stable",&Options::string,"stable description");
    port.PropertySet(&a,"stable","stable value"); original.PropertySet(&b,"stable","stable value");
    const char *value=port.PropertyGet("stable"), *description=port.DescribeProperty("stable");
    const char *oldValue=original.PropertyGet("stable"), *oldDescription=original.DescribeProperty("stable");
    for(int index=0;index<1024;++index) {
        const auto name="extra."+std::to_string(index);
        port.DefineProperty(name.c_str(),&Options::number,"unrelated"); original.DefineProperty(name.c_str(),&Options::number,"unrelated");
        port.PropertySet(&a,name.c_str(),"9"); original.PropertySet(&b,name.c_str(),"9");
    }
    if(value!=port.PropertyGet("stable") || description!=port.DescribeProperty("stable") || oldValue!=original.PropertyGet("stable") ||
        oldDescription!=original.DescribeProperty("stable") || !Text(value,oldValue) || !Text(description,oldDescription)) return false;
    // Safe snapshot of an input borrowed from this property's raw storage.
    port.DefineProperty("alias",&Options::string);
    port.PropertySet(&a,"alias","abcdef");
    if(!port.PropertySet(&a,"alias",port.PropertyGet("alias")+1) || a.string!="bcdef" || !Text(port.PropertyGet("alias"),"bcdef")) return false;
    // Unknown keys do not inspect or dereference the value pointer.
    if(port.PropertySet(nullptr,"unknown",reinterpret_cast<const char *>(1))) return false;
    return true;
}
bool Words() {
    Lexilla::OptionSet<Options> port; NotexReferenceOptions::OptionSet<Options> original;
    const char *empty[]={nullptr};
    const char *one[]={"",nullptr};
    const char *many[]={"","Keywords","","한글",nullptr};
    for(const auto words : std::array<const char *const *,4>{nullptr,empty,one,many}) {
        port.DefineWordListSets(words); original.DefineWordListSets(words);
        if(!Snapshot(port,original) || Lexilla::JoinWordListDescriptions(words)!=NotexReferenceOptions::JoinWordListDescriptions(words)) return false;
    }
    return Text(port.DescribeWordListSets(),"\nKeywords\n\n한글");
}
bool Released() {
    const size_t before=notex_options_live_count();
    for(int iteration=0;iteration<256;++iteration) {
        std::vector<Lexilla::OptionSet<Options>> sets;
        for(int index=0;index<8;++index) { Lexilla::OptionSet<Options> value; Define<decltype(value),Options>(value); sets.push_back(value); }
        sets[0]=sets[3]; sets[1]=std::move(sets[2]);
    }
    return before==notex_options_live_count();
}
#ifdef NOTEX_OPTION_ALLOCATION_TEST
bool NativeAllocationFailure() {
    Lexilla::OptionSet<Options> port; NotexReferenceOptions::OptionSet<Options> original;
    Define<decltype(port),Options>(port); Define<decltype(original),Options>(original);
    Options a,b; const std::string large(8192,'z');
    bool thrownA=false,thrownB=false;
    failAllocation=0;
    try { port.PropertySet(&a,"string",large.c_str()); } catch(const std::bad_alloc &) { thrownA=true; }
    failAllocation=1; // The original first allocates its raw-value std::string.
    try { original.PropertySet(&b,"string",large.c_str()); } catch(const std::bad_alloc &) { thrownB=true; }
    failAllocation=-1;
    return thrownA && thrownB && FieldsEqual(a,b) && Text(port.PropertyGet("string"),original.PropertyGet("string"));
}
#endif
}
extern "C" bool notex_compare_lexer_options_reference() {
    const size_t before=notex_options_live_count();
    try {
        if(!TypesAndCopies<Options>() || !TypesAndCopies<VirtualOptions>()) { std::fprintf(stderr,"OptionSet type/copy mismatch\n"); return false; }
        if(!DefinitionsAndLifetime()) { std::fprintf(stderr,"OptionSet definitions/lifetime mismatch\n"); return false; }
        if(!Words() || !Released()) { std::fprintf(stderr,"OptionSet word lists/cleanup mismatch\n"); return false; }
#ifdef NOTEX_OPTION_ALLOCATION_TEST
        if(!NativeAllocationFailure()) { std::fprintf(stderr,"OptionSet native allocation exception mismatch\n"); return false; }
#endif
        if(before!=notex_options_live_count()) return false;
        std::puts("PASS original OptionSet types, CRT conversion, raw values, layout, bindings, copies, pointer lifetime and cleanup");
        return true;
    } catch(const std::exception &error) { std::fprintf(stderr,"OptionSet exception: %s\n",error.what()); return false; }
}

#include <cstdint>
#include <cstdio>
#include <stdexcept>
#include <vector>
extern "C" intptr_t notex_selection_default(unsigned)noexcept;
extern "C" void notex_selection_commit(void*,void(*)(void*,unsigned,bool)noexcept)noexcept;
namespace NotexSelectionDefaultsReference {
struct SelectionPosition{intptr_t value;explicit SelectionPosition(intptr_t p):value(p){}};struct SelectionRange{SelectionPosition caret;explicit SelectionRange(SelectionPosition p):caret(p){}};
thread_local bool fail=false;thread_local bool reenter=false;
#define NOTEX_SELECTION_DEFAULTS class Selection{public:enum class SelTypes{none,stream,rectangle,lines,thin};size_t mainRange=9;bool moveExtends=true,tentativeMain=true;SelTypes selType=SelTypes::thin;std::vector<SelectionRange>ranges,rangesSaved;Selection();void CommitTentative()noexcept;void AddSelection(SelectionRange value){if(fail)throw std::runtime_error("selection append fault");ranges.push_back(value);}};
namespace Original{NOTEX_SELECTION_DEFAULTS
#include "notex_reference_selection_default_ctor.inc"
#include "notex_reference_selection_commit.inc"
}
namespace Port{NOTEX_SELECTION_DEFAULTS
#include "notex_selection_default_ctor.inc"
#include "notex_selection_commit.inc"
}
}
extern "C" bool notex_compare_selection_defaults_reference(){using namespace NotexSelectionDefaultsReference;size_t count=0;
 for(bool failure:{false,true}){fail=failure;bool a=false,b=false;try{Original::Selection value;}catch(...){a=true;}try{Port::Selection value;}catch(...){b=true;}if(a!=b)return false;++count;}fail=false;
 for(int n=0;n<129;++n)for(bool tentative:{false,true}){Original::Selection a;Port::Selection b;if(a.mainRange!=b.mainRange||a.moveExtends!=b.moveExtends||a.tentativeMain!=b.tentativeMain||int(a.selType)!=int(b.selType)||a.ranges.size()!=b.ranges.size()||a.ranges[0].caret.value!=b.ranges[0].caret.value)return false;for(int i=0;i<n;++i){a.rangesSaved.emplace_back(SelectionPosition(i));b.rangesSaved.emplace_back(SelectionPosition(i));}a.tentativeMain=b.tentativeMain=tentative;a.CommitTentative();b.CommitTentative();if(a.rangesSaved.size()!=b.rangesSaved.size()||a.rangesSaved.capacity()!=b.rangesSaved.capacity()||a.tentativeMain!=b.tentativeMain)return false;++count;}
 std::printf("PASS selection constructor/commit %zu original allocation/capacity/state cases\n",count);return true;}

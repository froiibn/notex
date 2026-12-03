#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <functional>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "CharacterType.h"
#include "Position.h"
#include "notex_autocomplete_controller_ffi.h"
namespace NotexAutocompleteControllerReference{
using namespace Scintilla;using Scintilla::Internal::Point;using Scintilla::Internal::MakeUpperCase;
#include "notex_reference_autocomplete_controller_compare.inc"
struct State{int seed=0,fail=-1;std::vector<std::tuple<int,int64_t,int64_t,std::string>>events;std::function<void(int)>on;
void Hit(int op,int64_t a=0,int64_t b=0,std::string text={}){events.emplace_back(op,a,b,std::move(text));if(on)on(op);if(static_cast<int>(events.size())==fail&&op!=4&&op!=10&&op!=11)throw std::runtime_error("autocomplete controller fault");}};
State*activeState=nullptr;
struct Window{};struct ListOptions{int value=0;};
struct ListBox{State*state;bool created=false,visible=false;int selected=-1;std::vector<std::string>values;
explicit ListBox(State*s):state(s){}static std::unique_ptr<ListBox>Allocate(){activeState->Hit(30);return std::make_unique<ListBox>(activeState);}
void SetOptions(ListOptions o){state->Hit(2,o.value);}void Create(Window&,int control,Point p,int height,bool unicode,Technology tech){state->Hit(3,control,height,std::to_string(p.x)+":"+std::to_string(p.y)+":"+std::to_string(unicode)+":"+std::to_string(static_cast<int>(tech)));created=true;}
void Clear()noexcept{state->Hit(4);values.clear();selected=-1;}void Show(bool on){state->Hit(8,on);visible=on;}void Select(int index){state->Hit(9,index);selected=index;}
bool Created()const noexcept{state->Hit(10);return created;}void Destroy()noexcept{state->Hit(11);created=false;visible=false;}
int Length(){state->Hit(19);return static_cast<int>(values.size());}std::string GetValue(int index){state->Hit(24,index);return values.at(index);}
};
#define NOTEX_COMPLETION_MEMBERS \
bool active;std::string stopChars,fillUpChars;char separator,typesep;std::vector<int>sortMatrix;bool ignoreCase,chooseSingle;AutoCompleteOption options;float imageScale;std::unique_ptr<ListBox>lb;Sci::Position posStart,startLen;bool cancelAtStartPos,autoHide,dropRestOfWord;CaseInsensitiveBehaviour ignoreCaseBehaviour;int widthLBDefault,heightLBDefault;Ordering autoSort; \
void Start(Window&,int,Sci::Position,Point,Sci::Position,int,bool,Technology,ListOptions);void Show(bool);void Cancel()noexcept;void Select(const char*);std::string GetValue(int index)const{return lb->GetValue(index);}
struct Original{NOTEX_COMPLETION_MEMBERS Original();~Original();};
struct Owned{NOTEX_COMPLETION_MEMBERS Owned();~Owned();};
#undef NOTEX_COMPLETION_MEMBERS
#define AutoComplete Original
#include "notex_reference_autocomplete_controller_constructor.inc"
#include "notex_reference_autocomplete_controller_destructor.inc"
#include "notex_reference_autocomplete_controller_start.inc"
#include "notex_reference_autocomplete_controller_show.inc"
#include "notex_reference_autocomplete_controller_cancel.inc"
#include "notex_reference_autocomplete_controller_select.inc"
#undef AutoComplete
#define AutoComplete Owned
#include "notex_autocomplete_controller_constructor.inc"
AutoComplete::~AutoComplete(){
#include "notex_autocomplete_controller_destructor_body.inc"
}
void AutoComplete::Start(Window&parent,int ctrlID,Sci::Position position,Point location,Sci::Position startLen_,int lineHeight,bool unicodeMode,Technology technology,ListOptions listOptions){
#include "notex_autocomplete_controller_start_body.inc"
}
void AutoComplete::Show(bool show){
#include "notex_autocomplete_controller_show_body.inc"
}
void AutoComplete::Cancel()noexcept{
#include "notex_autocomplete_controller_cancel_body.inc"
}
void AutoComplete::Select(const char*word){
#include "notex_autocomplete_controller_select_body.inc"
}
#undef AutoComplete
template<class A,class B>bool Equal(const A&a,const B&b){return a.active==b.active&&a.separator==b.separator&&a.typesep==b.typesep&&a.sortMatrix==b.sortMatrix&&a.ignoreCase==b.ignoreCase&&a.chooseSingle==b.chooseSingle&&a.options==b.options&&a.imageScale==b.imageScale&&a.posStart==b.posStart&&a.startLen==b.startLen&&a.cancelAtStartPos==b.cancelAtStartPos&&a.autoHide==b.autoHide&&a.dropRestOfWord==b.dropRestOfWord&&a.ignoreCaseBehaviour==b.ignoreCaseBehaviour&&a.widthLBDefault==b.widthLBDefault&&a.heightLBDefault==b.heightLBDefault&&a.autoSort==b.autoSort&&a.lb->created==b.lb->created&&a.lb->visible==b.lb->visible&&a.lb->selected==b.lb->selected&&a.lb->values==b.lb->values;}
bool Compare(){size_t cases=0;const std::vector<std::string>words={"","a","A","al","B","z","nomatch","\xff","\xe3"};const std::vector<std::string>base={"alpha","Alpha","ALPHA","alpine","Beta","beta","beta","zulu","\xff","\xe3\x81\x82"};for(int seed=0;seed<360;++seed)for(int kind=0;kind<4;++kind)for(int fail=-1;fail<20;++fail){State sa,sb;sa.seed=sb.seed=seed;activeState=&sa;auto ap=std::make_unique<Original>();activeState=&sb;auto bp=std::make_unique<Owned>();auto&a=*ap;auto&b=*bp;if(!Equal(a,b))return false;
auto prepare=[&](auto&e,State&state){e.active=seed%2;e.lb->created=seed%3!=0;e.lb->visible=seed%4!=0;e.lb->selected=seed%5-1;e.ignoreCase=seed%2;e.ignoreCaseBehaviour=static_cast<CaseInsensitiveBehaviour>(seed%3);e.autoHide=seed%3!=0;e.autoSort=static_cast<Ordering>(seed%3);e.posStart=seed%13;e.startLen=seed%7;for(int i=0;i<seed%31;++i)e.lb->values.push_back(base[(seed+i*7)%base.size()]);for(size_t i=0;i<e.lb->values.size();++i)e.sortMatrix.push_back(static_cast<int>(i));if(e.autoSort!=Ordering::PreSorted)std::sort(e.sortMatrix.begin(),e.sortMatrix.end(),[&](int x,int y){const auto&a=e.lb->values[x];const auto&b=e.lb->values[y];return e.ignoreCase?CompareNCaseInsensitive(a.c_str(),b.c_str(),std::max(a.size(),b.size())+1)<0:a<b;});state.on=[&e,seed](int op){if(op==24&&seed%7==0)e.autoHide=false;};state.fail=fail;state.events.clear();};prepare(a,sa);prepare(b,sb);bool fa=false,fb=false;Window window;auto run=[&](auto&e){if(kind==0)e.Start(window,seed,seed-20,Point(-1.5,27.25),seed%11,seed%29,seed%2,static_cast<Technology>(seed%4),ListOptions{seed});if(kind==1)e.Show(seed%2);if(kind==2)e.Cancel();if(kind==3)e.Select(words[seed%words.size()].c_str());};try{run(a);}catch(...){fa=true;}try{run(b);}catch(...){fb=true;}
if(fa!=fb||sa.events!=sb.events||!Equal(a,b)){std::fprintf(stderr,"autocomplete controller mismatch seed=%d kind=%d fail=%d caught=%d/%d events=%zu/%zu select=%d/%d\n",seed,kind,fail,fa,fb,sa.events.size(),sb.events.size(),a.lb->selected,b.lb->selected);for(const auto&[op,x,y,t]:sa.events)std::fprintf(stderr," A%d %lld %lld %s\n",op,static_cast<long long>(x),static_cast<long long>(y),t.c_str());for(const auto&[op,x,y,t]:sb.events)std::fprintf(stderr," B%d %lld %lld %s\n",op,static_cast<long long>(x),static_cast<long long>(y),t.c_str());return false;}sa.fail=sb.fail=-1;sa.on=sb.on={};ap.reset();bp.reset();if(sa.events!=sb.events)return false;++cases;}
std::printf("PASS autocomplete controller: %zu pristine constructor/lifecycle/sorted-custom-case-selection/reentry/throws/destructor cases\n",cases);return true;}
}
extern "C" bool notex_compare_autocomplete_controller_reference(){return NotexAutocompleteControllerReference::Compare();}

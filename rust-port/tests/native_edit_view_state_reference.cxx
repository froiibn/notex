#include <algorithm>
#include <array>
#include <cassert>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <exception>
#include <limits>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <stdexcept>
#include <string>
#include <string_view>
#include <thread>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Debugging.h"
#include "Geometry.h"
#include "CharacterType.h"
#include "Position.h"
namespace PortEditState {
#include "edit_view_state_fixture.inc"
#include "../engine/scintilla_edit_view_state_native.inc"
#include "../engine/scintilla_edit_view_state_methods.inc"
using Scintilla::Internal::ValidStyledText;
using Scintilla::Internal::DrawTextNoClipPhase;
}
namespace OriginalEditState {
#include "edit_view_state_fixture.inc"
#include "notex_reference_edit_view_state.inc"
}
extern "C" ptrdiff_t notex_edit_view_scalar(unsigned int,ptrdiff_t,ptrdiff_t)noexcept;
namespace {
template<typename A,typename B>bool Events(const A &a,const B &b){if(a.trace.events.size()!=b.trace.events.size())return false;for(size_t index=0;index<a.trace.events.size();++index){const auto &x=a.trace.events[index];const auto &y=b.trace.events[index];if(x.operation!=y.operation||x.id!=y.id||x.first!=y.first||x.second!=y.second||!(x.rectangle==y.rectangle)||x.real!=y.real||x.text!=y.text){std::fprintf(stderr,"edit-state event %zu operation %d/%d\n",index,x.operation,y.operation);return false;}}return true;}
bool CaseAndStyles(){
	for(int force=-1;force<6;++force)for(int ch=0;ch<256;++ch)for(int previous=0;previous<256;++previous)if(PortEditState::CaseForce(static_cast<PortEditState::Style::CaseForce>(force),static_cast<char>(ch),static_cast<char>(previous))!=OriginalEditState::CaseForce(static_cast<OriginalEditState::Style::CaseForce>(force),static_cast<char>(ch),static_cast<char>(previous)))return false;
	PortEditState::ViewStyle a;OriginalEditState::ViewStyle b;
	const unsigned char styles[]={0,1,63,64,255};
	for(size_t offset:{size_t{0},size_t{1},size_t{63},size_t{64},std::numeric_limits<size_t>::max(),std::numeric_limits<size_t>::max()-5})for(size_t length=0;length<6;++length)for(size_t constant:{size_t{0},size_t{63},size_t{64},std::numeric_limits<size_t>::max()})for(bool multiple:{false,true}){
		PortEditState::StyledText x{length,"text",multiple,constant,styles};OriginalEditState::StyledText y{length,"text",multiple,constant,styles};if(PortEditState::ValidStyledText(a,offset,x)!=OriginalEditState::ValidStyledText(b,offset,y))return false;
	}
	return true;
}
bool PhasesAndTabs(){
	PortEditState::Scene a;OriginalEditState::Scene b;
	for(int phase:{-1,0,1,2,3,255}){
		if(a.view->SetPhasesDraw(phase)!=b.view->SetPhasesDraw(phase)||a.view->LinesOverlap()!=b.view->LinesOverlap())return false;
		for(bool two:{false,true})if(a.view->SetTwoPhaseDraw(two)!=b.view->SetTwoPhaseDraw(two)||a.view->phasesDraw!=b.view->phasesDraw)return false;
	}
	if(std::thread::hardware_concurrency()!=0)for(unsigned int threads:{0U,1U,2U,1000U,std::numeric_limits<unsigned int>::max()}){a.view->SetLayoutThreads(threads);b.view->SetLayoutThreads(threads);if(a.view->GetLayoutThreads()!=b.view->GetLayoutThreads())return false;}
	if(notex_edit_view_scalar(3,0,0)!=1)return false;
	for(int phase=-1;phase<16;++phase){PortEditState::DrawTextNoClipPhase(&a.surface,PortEditState::PRectangle(0,0,20,12),a.style.styles[0],9.5,"한글",static_cast<PortEditState::DrawPhase>(phase));OriginalEditState::DrawTextNoClipPhase(&b.surface,OriginalEditState::PRectangle(0,0,20,12),b.style.styles[0],9.5,"한글",static_cast<OriginalEditState::DrawPhase>(phase));}
	for(int line:{-1,0,1,5}){
		if(a.view->ClearTabstops(line)!=b.view->ClearTabstops(line))return false;
		for(int stop:{-2,4,10,20,20})if(a.view->AddTabstop(line,stop)!=b.view->AddTabstop(line,stop))return false;
		for(double x=-20;x<40;x+=0.25)for(double width:{1.,8.,13.5})if(a.view->NextTabstopPos(line,x,width)!=b.view->NextTabstopPos(line,x,width))return false;
		for(int added:{0,1,3,-1,-3}){a.view->LinesAddedOrRemoved(line,added);b.view->LinesAddedOrRemoved(line,added);}
	}
	return Events(a,b);
}
bool Pixmaps(){
	for(int height:{1,2,3,12,19}){
		PortEditState::Scene a;OriginalEditState::Scene b;
		a.style.lineHeight=b.style.lineHeight=height;
		a.view->RefreshPixMaps(&a.surface,a.style);b.view->RefreshPixMaps(&b.surface,b.style);
		a.view->RefreshPixMaps(&a.surface,a.style);b.view->RefreshPixMaps(&b.surface,b.style);
		if(!Events(a,b))return false;
	}
	return true;
}
template<typename A,typename B>bool SinglesEqual(const A &a,const B &b){return static_cast<int>(a.view->singlesState)==static_cast<int>(b.view->singlesState)&&std::memcmp(a.view->singles,b.view->singles,sizeof(a.view->singles))==0;}
bool Singles(){
	for(int hidden:{-1,0,32,63})for(bool locking:{false,true}){
		PortEditState::Scene a;OriginalEditState::Scene b;
		if(hidden>=0)a.style.styles[hidden].visible=b.style.styles[hidden].visible=false;
		std::fill(std::begin(a.view->singles),std::end(a.view->singles),42.f);std::fill(std::begin(b.view->singles),std::end(b.view->singles),42.f);
		a.model.reprs->entries[12].stringRep=b.model.reprs->entries[12].stringRep="한글";
		a.view->CalculateSingles(a.model,&a.surface,a.style,locking);b.view->CalculateSingles(b.model,&b.surface,b.style,locking);
		if(!SinglesEqual(a,b)||!Events(a,b))return false;
		a.view->CalculateSingles(a.model,&a.surface,a.style,locking);b.view->CalculateSingles(b.model,&b.surface,b.style,locking);
		if(!SinglesEqual(a,b)||!Events(a,b))return false;
	}
	return true;
}
template<typename A>void ChangeRepresentation(void *context){auto &scene=*static_cast<A *>(context);for(auto &representation:scene.model.reprs->entries){representation.stringRep="X";representation.appearance=Scintilla::RepresentationAppearance::Blob;}scene.style.ctrlCharPadding=19;}
bool ReentrantSingles(){
	PortEditState::Scene a;OriginalEditState::Scene b;
	 a.view->posCache->afterMeasure=ChangeRepresentation<PortEditState::Scene>;a.view->posCache->callbackContext=&a;
	 b.view->posCache->afterMeasure=ChangeRepresentation<OriginalEditState::Scene>;b.view->posCache->callbackContext=&b;
	 a.view->CalculateSingles(a.model,&a.surface,a.style,true);b.view->CalculateSingles(b.model,&b.surface,b.style,true);
	 return SinglesEqual(a,b)&&Events(a,b);
}
bool LayoutAndFailures(){
	for(int line:{-1,0,1,17}){PortEditState::Scene a;OriginalEditState::Scene b;const auto first=a.view->RetrieveLineLayout(line,a.model);const auto second=b.view->RetrieveLineLayout(line,b.model);if(!first||!second||a.view->llc.arguments!=b.view->llc.arguments||!Events(a,b))return false;}
	for(int fail=0;fail<20;++fail){
		PortEditState::Scene a;OriginalEditState::Scene b;a.trace.failDraw=b.trace.failDraw=fail;
		bool first=false,second=false;
		try{a.view->CalculateSingles(a.model,&a.surface,a.style,true);}catch(const std::runtime_error &){first=true;}
		try{b.view->CalculateSingles(b.model,&b.surface,b.style,true);}catch(const std::runtime_error &){second=true;}
		if(first!=second||!SinglesEqual(a,b)||!Events(a,b))return false;
	}
	for(int fail=0;fail<15;++fail){
		PortEditState::Scene a;OriginalEditState::Scene b;a.trace.failDraw=b.trace.failDraw=fail;
		bool first=false,second=false;
		try{a.view->RefreshPixMaps(&a.surface,a.style);}catch(const std::runtime_error &){first=true;}
		try{b.view->RefreshPixMaps(&b.surface,b.style);}catch(const std::runtime_error &){second=true;}
		if(first!=second||!Events(a,b))return false;
	}
	return true;
}
}
extern "C" bool notex_compare_edit_view_state_reference(){
	if(!CaseAndStyles()||!PhasesAndTabs()||!Pixmaps()||!Singles()||!ReentrantSingles()||!LayoutAndFailures()){std::fputs("EditView state/cache policy comparison failed\n",stderr);return false;}
	std::puts("PASS original EditView phases, styled text, tab notifications, pixmaps, single-byte cache, layout retrieval and callbacks");return true;
}

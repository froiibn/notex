#include <algorithm>
#include <array>
#include <cassert>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <memory>
#include <optional>
#include <stdexcept>
#include <utility>
#include <vector>
#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Position.h"
namespace PortHit{
#include "edit_view_hit_fixture.inc"
#include "../engine/scintilla_edit_view_hit_native.inc"
#include "../engine/scintilla_edit_view_hit_methods.inc"
}
namespace OriginalHit{
#include "edit_view_hit_fixture.inc"
#include "notex_reference_edit_view_hit.inc"
}
namespace{
template<typename A,typename B>bool Events(const A&a,const B&b){if(a.trace.events.size()!=b.trace.events.size()){std::fprintf(stderr,"hit event count %zu/%zu\n",a.trace.events.size(),b.trace.events.size());return false;}for(size_t index=0;index<a.trace.events.size();++index){const auto&x=a.trace.events[index];const auto&y=b.trace.events[index];if(x.operation!=y.operation||x.first!=y.first||x.second!=y.second||x.real!=y.real){std::fprintf(stderr,"hit event %zu operation %d/%d argument %td/%td\n",index,x.operation,y.operation,x.first,y.first);return false;}}return true;}
template<typename A,typename B>bool Position(A a,B b){return a.Position()==b.Position()&&a.VirtualSpace()==b.VirtualSpace();}
bool Location(){
	for(bool bidi:{false,true})for(bool surface:{false,true})for(bool missing:{false,true})for(int position:{-1,0,1,4,8,12,13,16,17,21,34,51,67})for(int space:{0,1,4})for(int end:{0,1,2,3}){
		PortHit::Scene a;OriginalHit::Scene b;a.model.bidi=b.model.bidi=bidi;a.view.missingLayout=b.view.missingLayout=missing;
		const auto x=a.view.LocationFromPosition(surface?&a.surface:nullptr,a.model,PortHit::SelectionPosition(position,space),1,a.style,static_cast<PortHit::PointEnd>(end),PortHit::PRectangle(0,0,200,100));
		const auto y=b.view.LocationFromPosition(surface?&b.surface:nullptr,b.model,OriginalHit::SelectionPosition(position,space),1,b.style,static_cast<OriginalHit::PointEnd>(end),OriginalHit::PRectangle(0,0,200,100));
		if(x!=y||!Events(a,b)){std::fprintf(stderr,"location position %d space %d bidi %d\n",position,space,bidi);return false;}
	}
	return true;
}
bool Ranges(){
	for(bool surface:{false,true})for(bool missing:{false,true})for(int line=-1;line<15;++line){
		PortHit::Scene a;OriginalHit::Scene b;a.view.missingLayout=b.view.missingLayout=missing;
		const auto x=a.view.RangeDisplayLine(surface?&a.surface:nullptr,a.model,line,a.style);const auto y=b.view.RangeDisplayLine(surface?&b.surface:nullptr,b.model,line,b.style);
		if(x.start!=y.start||x.end!=y.end||!Events(a,b))return false;
	}
	return true;
}
bool HitLocations(){
	for(bool bidi:{false,true})for(bool surface:{false,true})for(bool missing:{false,true})for(int flags=0;flags<8;++flags)for(double x:{-20.,30.,31.5,50.,100.,200.})for(double y:{-15.,0.,12.,24.,36.,119.,144.,180.}){
		PortHit::Scene a;OriginalHit::Scene b;a.model.bidi=b.model.bidi=bidi;a.view.missingLayout=b.view.missingLayout=missing;
		const auto first=a.view.SPositionFromLocation(surface?&a.surface:nullptr,a.model,PortHit::PointDocument(x,y),(flags&1)!=0,(flags&2)!=0,(flags&4)!=0,a.style,PortHit::PRectangle(0,0,200,100));
		const auto second=b.view.SPositionFromLocation(surface?&b.surface:nullptr,b.model,OriginalHit::PointDocument(x,y),(flags&1)!=0,(flags&2)!=0,(flags&4)!=0,b.style,OriginalHit::PRectangle(0,0,200,100));
		if(!Position(first,second)||!Events(a,b)){std::fprintf(stderr,"hit location %.2f/%.2f flags%d bidi%d\n",x,y,flags,bidi);return false;}
	}
	return true;
}
bool Endpoints(){
	for(bool surface:{false,true})for(bool missing:{false,true})for(int position=0;position<69;++position){
		for(bool start:{false,true}){
			PortHit::Scene a;OriginalHit::Scene b;a.view.missingLayout=b.view.missingLayout=missing;
			if(a.view.StartEndDisplayLine(surface?&a.surface:nullptr,a.model,position,start,a.style)!=b.view.StartEndDisplayLine(surface?&b.surface:nullptr,b.model,position,start,b.style)||!Events(a,b))return false;
		}
		PortHit::Scene a;OriginalHit::Scene b;a.view.missingLayout=b.view.missingLayout=missing;
		if(a.view.DisplayFromPosition(surface?&a.surface:nullptr,a.model,position,a.style)!=b.view.DisplayFromPosition(surface?&b.surface:nullptr,b.model,position,b.style)||!Events(a,b))return false;
	}
	for(bool surface:{false,true})for(bool missing:{false,true})for(int line=-1;line<6;++line)for(int x:{-20,0,10,20,100,200}){
		PortHit::Scene a;OriginalHit::Scene b;a.view.missingLayout=b.view.missingLayout=missing;
		if(!Position(a.view.SPositionFromLineX(surface?&a.surface:nullptr,a.model,line,x,a.style),b.view.SPositionFromLineX(surface?&b.surface:nullptr,b.model,line,x,b.style))||!Events(a,b))return false;
	}
	return true;
}
template<typename Scene>void ChangeOnScreenDrop(void *context){auto&scene=*static_cast<Scene *>(context);scene.style.styles[3].spaceWidth=9.25;}
bool Scope(){
	PortHit::Scene a;OriginalHit::Scene b;a.model.bidi=b.model.bidi=true;
	a.surface.onDrop=ChangeOnScreenDrop<PortHit::Scene>;a.surface.dropContext=&a;b.surface.onDrop=ChangeOnScreenDrop<OriginalHit::Scene>;b.surface.dropContext=&b;
	const auto x=a.view.LocationFromPosition(&a.surface,a.model,PortHit::SelectionPosition(5,3),0,a.style,PortHit::PointEnd::start,PortHit::PRectangle(0,0,200,100));
	const auto y=b.view.LocationFromPosition(&b.surface,b.model,OriginalHit::SelectionPosition(5,3),0,b.style,OriginalHit::PointEnd::start,OriginalHit::PRectangle(0,0,200,100));
	return x==y&&Events(a,b);
}
bool Failures(){
	for(int operation=0;operation<6;++operation)for(int fail=0;fail<12;++fail){
		PortHit::Scene a;OriginalHit::Scene b;a.model.bidi=b.model.bidi=true;a.trace.fail=b.trace.fail=fail;bool first=false,second=false;
		auto run=[](auto &scene,int mode){using S=std::remove_reference_t<decltype(scene)>;if constexpr(std::is_same_v<S,PortHit::Scene>){switch(mode){case 0:scene.view.LocationFromPosition(&scene.surface,scene.model,PortHit::SelectionPosition(5,1),0,scene.style,PortHit::PointEnd::start,PortHit::PRectangle(0,0,200,100));break;case 1:scene.view.RangeDisplayLine(&scene.surface,scene.model,2,scene.style);break;case 2:scene.view.SPositionFromLocation(&scene.surface,scene.model,PortHit::PointDocument(100,20),false,true,true,scene.style,PortHit::PRectangle(0,0,200,100));break;case 3:scene.view.SPositionFromLineX(&scene.surface,scene.model,1,100,scene.style);break;case 4:scene.view.DisplayFromPosition(&scene.surface,scene.model,20,scene.style);break;case 5:scene.view.StartEndDisplayLine(&scene.surface,scene.model,21,false,scene.style);break;}}
			else{switch(mode){case 0:scene.view.LocationFromPosition(&scene.surface,scene.model,OriginalHit::SelectionPosition(5,1),0,scene.style,OriginalHit::PointEnd::start,OriginalHit::PRectangle(0,0,200,100));break;case 1:scene.view.RangeDisplayLine(&scene.surface,scene.model,2,scene.style);break;case 2:scene.view.SPositionFromLocation(&scene.surface,scene.model,OriginalHit::PointDocument(100,20),false,true,true,scene.style,OriginalHit::PRectangle(0,0,200,100));break;case 3:scene.view.SPositionFromLineX(&scene.surface,scene.model,1,100,scene.style);break;case 4:scene.view.DisplayFromPosition(&scene.surface,scene.model,20,scene.style);break;case 5:scene.view.StartEndDisplayLine(&scene.surface,scene.model,21,false,scene.style);break;}}};
		try{run(a,operation);}catch(const std::runtime_error&){first=true;}try{run(b,operation);}catch(const std::runtime_error&){second=true;}
		if(first!=second||!Events(a,b)){std::fprintf(stderr,"hit failure operation %d fail %d\n",operation,fail);return false;}
	}
	return true;
}
}
extern "C" bool notex_compare_edit_view_hit_reference(){
	if(!Location()||!Ranges()||!HitLocations()||!Endpoints()||!Scope()||!Failures()){std::fputs("EditView hit-testing comparison failed\n",stderr);return false;}
	std::puts("PASS original EditView coordinate/hit testing, wrapped endpoints, bidi lifetimes, virtual space and exceptions");return true;
}

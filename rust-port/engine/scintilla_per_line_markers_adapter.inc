struct NotexMarkerListRequest{int target,handle,number;bool done,found;int result;const void*pointer;};
extern "C" void notex_marker_list_query(int,void*,void(*)(void*,int,NotexMarkerListRequest*)noexcept,NotexMarkerListRequest*)noexcept;
extern "C" bool notex_marker_handle_matches(int,int)noexcept;
extern "C" bool notex_marker_number_remove(int,int,bool,bool*)noexcept;
#define NOTEX_MARKER_LIST_CONTEXT \
 struct Context{decltype(mhList.cbegin())current,end;};Context c{mhList.cbegin(),mhList.cend()}; \
 const auto call=[](void*opaque,int op,NotexMarkerListRequest*r)noexcept{auto&c=*static_cast<Context*>(opaque);switch(op){case 0:r->done=c.current==c.end;break;case 1:r->handle=c.current->handle;r->number=c.current->number;r->pointer=&*c.current;break;case 2:++c.current;break;}};
int MarkerHandleSet::MarkValue()const noexcept{NOTEX_MARKER_LIST_CONTEXT NotexMarkerListRequest r{};notex_marker_list_query(0,&c,call,&r);return r.result;}
bool MarkerHandleSet::Contains(int handle)const noexcept{NOTEX_MARKER_LIST_CONTEXT NotexMarkerListRequest r{};r.target=handle;notex_marker_list_query(1,&c,call,&r);return r.found;}
MarkerHandleNumber const*MarkerHandleSet::GetMarkerHandleNumber(int which)const noexcept{NOTEX_MARKER_LIST_CONTEXT NotexMarkerListRequest r{};r.target=which;notex_marker_list_query(2,&c,call,&r);return static_cast<const MarkerHandleNumber*>(r.pointer);}
#undef NOTEX_MARKER_LIST_CONTEXT
void MarkerHandleSet::RemoveHandle(int handle){mhList.remove_if([handle](const MarkerHandleNumber&mhn)noexcept{return notex_marker_handle_matches(mhn.handle,handle);});}
bool MarkerHandleSet::RemoveNumber(int number,bool all){bool performed=false;mhList.remove_if([&](const MarkerHandleNumber&mhn)noexcept{return notex_marker_number_remove(mhn.number,number,all,&performed);});return performed;}

struct NotexLineMarkerQuery{ptrdiff_t line;int index,mask;ptrdiff_t result;const void*slot;const void*node;ptrdiff_t length;bool flag;int value;};
extern "C" void notex_line_marker_query(int,void*,void(*)(void*,int,NotexLineMarkerQuery*)noexcept,NotexLineMarkerQuery*)noexcept;
#define NOTEX_LINE_MARKER_QUERY_CONTEXT \
 const auto call=[](void*opaque,int op,NotexLineMarkerQuery*r)noexcept{const auto&d=*static_cast<const LineMarkers*>(opaque);switch(op){case 0:r->length=d.markers.Length();break;case 1:r->slot=d.markers[r->line].get();break; \
 case 2:r->flag=static_cast<const MarkerHandleSet*>(r->slot)->Contains(r->index);break; \
 case 3:r->node=static_cast<const MarkerHandleSet*>(r->slot)->GetMarkerHandleNumber(r->index);break; \
 case 4:r->value=static_cast<const MarkerHandleSet*>(r->slot)->MarkValue();break; \
 case 5:r->value=static_cast<const MarkerHandleNumber*>(r->node)->handle;break;case 6:r->value=static_cast<const MarkerHandleNumber*>(r->node)->number;break;}};
Sci::Line LineMarkers::LineFromHandle(int handle)const noexcept{NOTEX_LINE_MARKER_QUERY_CONTEXT NotexLineMarkerQuery r{};r.index=handle;notex_line_marker_query(0,const_cast<LineMarkers*>(this),call,&r);return r.result;}
int LineMarkers::HandleFromLine(Sci::Line line,int which)const noexcept{NOTEX_LINE_MARKER_QUERY_CONTEXT NotexLineMarkerQuery r{};r.line=line;r.index=which;notex_line_marker_query(1,const_cast<LineMarkers*>(this),call,&r);return static_cast<int>(r.result);}
int LineMarkers::NumberFromLine(Sci::Line line,int which)const noexcept{NOTEX_LINE_MARKER_QUERY_CONTEXT NotexLineMarkerQuery r{};r.line=line;r.index=which;notex_line_marker_query(2,const_cast<LineMarkers*>(this),call,&r);return static_cast<int>(r.result);}
int LineMarkers::MarkValue(Sci::Line line)const noexcept{NOTEX_LINE_MARKER_QUERY_CONTEXT NotexLineMarkerQuery r{};r.line=line;notex_line_marker_query(3,const_cast<LineMarkers*>(this),call,&r);return static_cast<int>(r.result);}
Sci::Line LineMarkers::MarkerNext(Sci::Line start,int mask)const noexcept{NOTEX_LINE_MARKER_QUERY_CONTEXT NotexLineMarkerQuery r{};r.line=start;r.mask=mask;notex_line_marker_query(4,const_cast<LineMarkers*>(this),call,&r);return r.result;}
#undef NOTEX_LINE_MARKER_QUERY_CONTEXT

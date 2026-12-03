 struct Context{
  Editor&editor;SurfaceID sid;const SelectionPosition*selection;std::exception_ptr failure;
  std::unique_ptr<Surface>result;std::optional<AutoSurface>surface;std::shared_ptr<LineLayout>line;
 }context{*const_cast<Editor*>(this),notexSID,notexSelection,{},{},{},{}};
 const auto callback=+[](void*opaque,unsigned operation,NotexSurfaceGeometryValue*value)noexcept{
  auto&state=*static_cast<Context*>(opaque);auto&editor=state.editor;auto&v=*value;
  try{switch(operation){
   case 0:v.a=reinterpret_cast<ptrdiff_t>(editor.wMain.GetID());break;case 1:state.result=Surface::Allocate(static_cast<Technology>(v.a));break;case 2:v.a=static_cast<int>(editor.technology);break;
   case 3:state.result->Init(reinterpret_cast<WindowID>(v.a));break;case 4:state.result->Init(state.sid,reinterpret_cast<WindowID>(v.a));break;case 5:state.result->SetMode(editor.CurrentSurfaceMode());break;
   case 6:state.surface.emplace(&editor);break;case 7:state.line=editor.view.RetrieveLineLayout(v.a,editor);break;case 8:v.a=static_cast<Surface*>(*state.surface)!=nullptr;break;case 9:v.a=static_cast<bool>(state.line);break;
   case 10:editor.view.LayoutLine(editor,*state.surface,editor.vs,state.line.get(),editor.wrapWidth);break;case 11:v.a=state.line->lines;break;
   case 12:v.rect=editor.GetTextRectangle();break;case 13:editor.RefreshStyleData();break;
   case 14:{const auto point=editor.view.LocationFromPosition(*state.surface,editor,*state.selection,editor.topLine,editor.vs,static_cast<PointEnd>(v.a),v.rect);v.x=point.x;v.y=point.y;break;}
   case 15:{const auto point=editor.LocationFromPosition(*state.selection);v.x=point.x;v.y=point.y;break;}
   case 16:v.a=editor.vs.textStart;break;case 17:v.a=editor.xOffset;break;case 18:{const auto point=editor.GetVisibleOriginInMain();v.x=point.x;v.y=point.y;break;}
   case 19:{const auto point=editor.DocumentPointFromView(Point(v.x,v.y));v.x=point.x;v.y=point.y;break;}
   case 20:{const auto position=editor.view.SPositionFromLocation(*state.surface,editor,PointDocument(v.x,v.y),v.a&1,v.a&2,v.a&4,editor.vs,v.rect);v.a=position.Position();v.b=position.VirtualSpace();break;}
   case 21:v.a=editor.pdoc->LinesTotal();break;case 22:v.a=editor.pdoc->Length();break;
   case 23:{const auto position=editor.view.SPositionFromLineX(*state.surface,editor,v.a,static_cast<int>(v.b),editor.vs);v.a=position.Position();v.b=position.VirtualSpace();break;}
   case 24:v.a=editor.vs.lineHeight;break;case 25:v.a=editor.topLine;break;case 26:v.a=editor.pcs->DocFromDisplay(v.a);break;
   case 27:v.a=editor.view.DisplayFromPosition(*state.surface,editor,v.a,editor.vs);break;
   case 28:{const auto range=editor.view.RangeDisplayLine(*state.surface,editor,v.a,editor.vs);v.a=range.start;v.b=range.end;break;}
   case 29:v.a=editor.view.StartEndDisplayLine(*state.surface,editor,v.a,v.b!=0,editor.vs);break;
  }return true;}catch(...){state.failure=std::current_exception();return false;}
 };

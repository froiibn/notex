 struct Context{Editor&editor;Document*requested;std::exception_ptr failure;std::optional<AutoSurface>surface;}context{*this,notexDocument,{},{}};
 const auto callback=+[](void*opaque,unsigned operation,ptrdiff_t value,ptrdiff_t*output)noexcept{
  auto&state=*static_cast<Context*>(opaque);auto&editor=state.editor;
  try{switch(operation){
   case 0:editor.pdoc->RemoveWatcher(&editor,nullptr);break;case 1:editor.pdoc->Release();break;case 2:editor.pdoc=state.requested;break;case 3:editor.pdoc=new Document(DocumentOption::Default);break;
   case 4:editor.pdoc->AddRef();break;case 5:editor.modelState.reset();break;case 6:*output=editor.pdoc->IsLarge();break;case 7:editor.pcs=ContractionStateCreate(value!=0);break;
   case 8:editor.sel.Clear();break;case 9:editor.targetRange=SelectionSegment();break;case 10:editor.braces[value]=Sci::invalidPosition;break;
   case 11:editor.vs.ReleaseAllExtendedStyles();break;case 12:editor.SetRepresentations();break;case 13:editor.scrollToAfterWrap.reset();break;case 14:editor.pcs->Clear();break;case 15:*output=editor.pdoc->LinesTotal();break;
   case 16:editor.pcs->InsertLines(0,value);break;case 17:editor.SetAnnotationHeights(0,value);break;case 18:editor.view.llc.Deallocate();break;case 19:editor.NeedWrapping();break;
   case 20:editor.hotspot={};break;case 21:editor.hoverIndicatorPos=value;break;case 22:editor.view.ClearAllTabstops();break;case 23:editor.pdoc->AddWatcher(&editor,nullptr);break;case 24:editor.SetScrollBars();break;case 25:editor.Redraw();break;
   case 26:state.surface.emplace(&editor);break;case 27:*output=(*state.surface)->SupportsFeature(static_cast<Supports>(value));break;
  }return true;}catch(...){state.failure=std::current_exception();return false;}
 };

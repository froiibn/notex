 struct Context{
  Editor&editor;Surface*surface;std::exception_ptr failure;
  std::vector<int>heights;std::optional<ElapsedPeriod>timer;std::atomic<size_t>next{0};
  SignificantLines significant{};std::mutex retrieve;std::shared_ptr<LineLayout>large;
  std::optional<AutoSurface>owned;std::shared_ptr<LineLayout>line;
 }context{*const_cast<Editor *>(this),notexSurface,{}};
 const auto callback=+[](void*opaque,unsigned operation,NotexWrapValue*value)noexcept{
  auto&state=*static_cast<Context*>(opaque);auto&editor=state.editor;auto&v=*value;
  try{switch(operation){
   case 0:v.a=static_cast<int>(editor.vs.wrap.state);break;
   case 1:v.a=editor.wrapPending.AddRange(v.a,v.b);break;
   case 2:editor.view.llc.Invalidate(LineLayout::ValidLevel::positions);break;
   case 3:v.a=editor.wrapPending.NeedsWrap();break;case 4:v.a=editor.SetIdle(true);break;
   case 5:v.a=static_cast<int>(editor.vs.annotationVisible);break;case 6:v.a=editor.pdoc->AnnotationLines(v.a);break;
   case 7:state.line=editor.view.RetrieveLineLayout(v.a,editor);v.a=static_cast<bool>(state.line);break;
   case 8:editor.view.LayoutLine(editor,state.surface,editor.vs,state.line.get(),editor.wrapWidth);break;
   case 9:v.a=state.line->lines;break;case 10:v.a=editor.pcs->SetHeight(v.a,static_cast<int>(v.b));break;
   case 11:state.heights.resize(static_cast<size_t>(v.a));break;case 12:v.a=editor.view.maxLayoutThreads;break;
   case 13:v.a=state.surface->SupportsFeature(Supports::ThreadSafeMeasureWidths);break;
   case 14:state.timer.emplace();break;case 15:v.a=editor.pdoc->SciLineFromPosition(editor.sel.MainCaret());break;
   case 16:v.a=editor.pcs->DocFromDisplay(editor.topLine);break;case 17:v.a=editor.LinesOnScreen();break;case 18:v.a=static_cast<int>(editor.view.llc.GetLevel());break;
   case 19:state.significant={v.a,v.b,v.c,static_cast<LineCache>(v.d)};break;
   case 20:{
    const ptrdiff_t first=v.b;const size_t count=static_cast<size_t>(v.c);const bool multi=v.d!=0;
    RunThreads(static_cast<size_t>(v.a),[&state,&editor,first,count,multi](){
     struct Worker{Context&outer;std::shared_ptr<LineLayout>temporary,line;std::exception_ptr failure;}worker{state,{},{},{}};
     const auto step=+[](void*opaque,unsigned operation,NotexWrapValue*value)noexcept{
      auto&worker=*static_cast<Worker*>(opaque);auto&state=worker.outer;auto&editor=state.editor;auto&v=*value;
      try{switch(operation){
       case 0:worker.temporary=std::make_shared<LineLayout>(-1,static_cast<int>(v.a));break;
       case 1:v.a=state.next.fetch_add(1,std::memory_order_acq_rel);break;
       case 2:v.a=editor.pdoc->LineLength(v.a);break;case 3:v.a=state.significant.LineMayCache(v.a);break;
       case 4:{std::lock_guard<std::mutex>guard(state.retrieve);worker.line=editor.view.RetrieveLineLayout(v.a,editor);break;}
       case 5:worker.line=worker.temporary;worker.line->ReSet(v.a,v.b);break;
       case 6:editor.view.LayoutLine(editor,state.surface,editor.vs,worker.line.get(),editor.wrapWidth,v.a!=0);break;
       case 7:state.heights[static_cast<size_t>(v.a)]=worker.line->lines;break;case 8:worker.line.reset();break;
       case 9:worker.line=editor.view.RetrieveLineLayout(v.a,editor);break;
      }return true;}catch(...){worker.failure=std::current_exception();return false;}
     };
     notex_editor_wrap_worker(&worker,first,count,multi,step);if(worker.failure)std::rethrow_exception(worker.failure);
    });break;
   }
   case 21:v.x=state.timer->Duration(v.a!=0);break;case 22:state.large=std::make_shared<LineLayout>(-1,static_cast<int>(v.a));break;
   case 23:v.a=state.heights[static_cast<size_t>(v.a)];break;case 24:v.a=editor.pdoc->LineLength(v.a);break;
   case 25:v.a=state.significant.LineMayCache(v.a);break;case 26:state.line=editor.view.RetrieveLineLayout(v.a,editor);break;
   case 27:state.line=state.large;state.line->ReSet(v.a,v.b);break;case 28:editor.view.LayoutLine(editor,state.surface,editor.vs,state.line.get(),editor.wrapWidth);break;
   case 29:state.heights[static_cast<size_t>(v.a)]=state.line->lines;break;case 30:state.line.reset();break;
   case 31:{const auto end=v.a,start=v.b;
    v.a=editor.pdoc->LineStart(end);v.b=editor.pdoc->LineStart(start);
    break;}
   case 32:editor.wrapPending.Wrapped(v.a);break;case 33:editor.durationWrapOneByte.AddSample(static_cast<size_t>(v.a),v.x);break;
   case 34:v.a=editor.topLine;break;case 35:v.a=editor.wrapWidth;break;case 36:editor.wrapWidth=static_cast<int>(v.a);break;
   case 37:v.a=editor.pdoc->LinesTotal();break;case 38:editor.wrapPending.Reset();break;case 39:v.a=editor.wrapPending.start;break;
   case 40:editor.wrapPending.start=v.a;break;case 41:v.a=editor.wrapPending.end;break;case 42:v.a=editor.pcs->DocFromDisplay(v.a);break;
   case 43:v.a=editor.scrollToAfterWrap.has_value();break;case 44:v.a=editor.scrollToAfterWrap->lineDoc;v.b=editor.scrollToAfterWrap->subLine;break;
   case 45:v.a=editor.pcs->DisplayFromDoc(v.a);break;case 46:v.a=editor.durationWrapOneByte.ActionsInAllowedTime(v.x);break;
   case 47:v.a=editor.pdoc->LineFromPositionAfter(v.a,static_cast<size_t>(v.b));break;case 48:v.a=editor.pcs->LinesInDoc();break;case 49:v.a=editor.pcs->GetVisible(v.a);break;
   case 50:v.a=editor.pdoc->LineStart(v.a);break;case 51:editor.pdoc->EnsureStyledTo(v.a);break;case 52:v.rect=editor.GetClientRectangle();break;
   case 53:v.a=editor.vs.textStart;break;case 54:v.a=editor.vs.rightMarginWidth;break;case 55:editor.RefreshStyleData();break;
   case 56:state.owned.emplace(&editor);v.a=static_cast<Surface *>(*state.owned)!=nullptr;break;
   case 57:v.a=editor.WrapBlock(*state.owned,v.a,v.b);break;case 58:v.a=editor.pcs->DisplayFromDocSub(v.a,v.b);break;
   case 59:state.owned.reset();break;case 60:editor.scrollToAfterWrap.reset();break;case 61:editor.insideWrapScroll=v.a!=0;break;
   case 62:editor.SetScrollBars();break;case 63:v.a=editor.MaxScrollPos();break;case 64:editor.SetTopLine(v.a);break;case 65:editor.SetVerticalScrollPos();break;
  }return true;}catch(...){state.failure=std::current_exception();return false;}
 };

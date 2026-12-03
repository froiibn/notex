 struct Context{Editor&editor;std::exception_ptr failure;}context{*this,{}};
 const auto callback=+[](void*opaque,unsigned operation,ptrdiff_t value,ptrdiff_t*)noexcept{
  auto&state=*static_cast<Context*>(opaque);auto&editor=state.editor;
  try{switch(operation){
   case 0:editor.pdoc->decorations->DeleteLexerDecorations();break;case 1:editor.pdoc->StartStyling(0);break;case 2:editor.pdoc->SetStyleFor(editor.pdoc->Length(),0);break;
   case 3:editor.pcs->ShowAll();break;case 4:editor.SetAnnotationHeights(0,editor.pdoc->LinesTotal());break;case 5:editor.pdoc->ClearLevels();break;
   case 7:editor.sel.DropSelection(static_cast<size_t>(value));break;case 8:editor.ContainerNeedsUpdate(Update::Selection);break;case 9:editor.Redraw();break;
  }return true;}catch(...){state.failure=std::current_exception();return false;}
 };

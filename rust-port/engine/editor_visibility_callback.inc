 struct Context{Editor&editor;const SelectionRange&range;std::exception_ptr failure;}context{*this,range,{}};
 const auto callback=+[](void*opaque,unsigned operation,NotexVisibilityValue*value)noexcept{
  auto&state=*static_cast<Context*>(opaque);auto&editor=state.editor;auto&v=*value;
  try{switch(operation){
   case 0:v.rect=editor.GetTextRectangle();break;case 1:{const auto point=editor.GetVisibleOriginInMain();v.x=point.x;v.y=point.y;break;}
   case 2:{const auto point=editor.LocationFromPosition(state.range.caret);v.x=point.x;v.y=point.y;break;}
   case 3:{const auto point=editor.LocationFromPosition(state.range.anchor);v.x=point.x;v.y=point.y;break;}
   case 4:v.a=editor.vs.lineHeight;break;case 5:v.a=editor.xOffset;break;case 6:v.a=editor.topLine;break;
   case 7:v.a=editor.DisplayFromPosition(state.range.caret.Position());break;case 8:v.a=editor.LinesOnScreen();break;case 9:v.a=state.range.caret==state.range.anchor;break;
   case 10:v.a=editor.DisplayFromPosition(state.range.anchor.Position());break;case 11:v.a=editor.MaxScrollPos();break;case 12:v.a=editor.Wrapping();break;
   case 13:v.a=editor.vs.IsBlockCaretStyle();break;case 14:v.a=editor.view.imeCaretBlockOverride;break;case 15:v.x=editor.vs.aveCharWidth;break;
  }return true;}catch(...){state.failure=std::current_exception();return false;}
 };

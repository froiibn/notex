 struct Context{Editor&editor;size_t style;std::exception_ptr failure;}context{*this,wParam,{}};
 const auto callback=+[](void*opaque,unsigned operation,ptrdiff_t value,ptrdiff_t*output)noexcept{
  auto&state=*static_cast<Context*>(opaque);auto&editor=state.editor;const auto style=state.style;
  try{switch(operation){
   case 0:editor.vs.EnsureStyle(style);break;
   case 1:editor.vs.styles[style].fore=ColourRGBA(static_cast<int>(value));break;case 2:editor.vs.styles[style].back=ColourRGBA(static_cast<int>(value));break;
   case 3:editor.vs.styles[style].weight=static_cast<FontWeight>(value);break;case 4:editor.vs.styles[style].stretch=static_cast<FontStretch>(value);break;
   case 5:editor.vs.styles[style].italic=value!=0;break;case 6:editor.vs.styles[style].eolFilled=value!=0;break;case 7:editor.vs.styles[style].size=static_cast<int>(value);break;
   case 8:editor.vs.SetStyleFontName(static_cast<int>(style),ConstCharPtrFromSPtr(value));break;case 9:editor.vs.styles[style].underline=value!=0;break;
   case 10:editor.vs.styles[style].caseForce=static_cast<Style::CaseForce>(value);break;case 11:editor.vs.styles[style].characterSet=static_cast<CharacterSet>(value);break;
   case 12:editor.vs.styles[style].visible=value!=0;break;case 13:editor.vs.styles[style].changeable=value!=0;break;case 14:editor.vs.styles[style].hotspot=value!=0;break;case 15:editor.vs.styles[style].checkMonospaced=value!=0;break;
   case 20:*output=reinterpret_cast<ptrdiff_t>(editor.vs.styles[style].invisibleRepresentation);break;case 21:*output=UTF8Classify(ConstCharPtrFromSPtr(value));break;
   case 22:editor.pdoc->SetCaseFolder(nullptr);break;case 23:editor.InvalidateStyleRedraw();break;
   case 101:*output=editor.vs.styles[style].fore.AsInteger();break;case 102:*output=editor.vs.styles[style].back.AsInteger();break;
   case 103:*output=static_cast<ptrdiff_t>(editor.vs.styles[style].weight);break;case 104:*output=static_cast<ptrdiff_t>(editor.vs.styles[style].stretch);break;
   case 105:*output=editor.vs.styles[style].italic;break;case 106:*output=editor.vs.styles[style].eolFilled;break;case 107:*output=editor.vs.styles[style].size;break;
   case 108:*output=editor.StringResult(value,editor.vs.styles[style].fontName);break;case 109:*output=editor.vs.styles[style].underline;break;
   case 110:*output=static_cast<int>(editor.vs.styles[style].caseForce);break;case 111:*output=static_cast<ptrdiff_t>(editor.vs.styles[style].characterSet);break;
   case 112:*output=editor.vs.styles[style].visible;break;case 113:*output=editor.vs.styles[style].changeable;break;case 114:*output=editor.vs.styles[style].hotspot;break;case 115:*output=editor.vs.styles[style].checkMonospaced;break;
   case 120:*output=editor.StringResult(value,editor.vs.styles[style].invisibleRepresentation);break;
  }return true;}catch(...){state.failure=std::current_exception();return false;}
 };

bool CallTip::NotexContext::Call(void *opaque,int op,NotexCallTipRequest *r)noexcept{
 auto &c=*static_cast<NotexContext*>(opaque);auto &t=c.tip;
 return GuardEngineCallback(c.failure,false,[&]{
  switch(op){
  case 0:r->i[0]=t.val.empty();break;
  case 1:{const auto rc=t.wCallTip.GetClientPosition();r->f[0]=rc.left;r->f[1]=rc.top;r->f[2]=rc.right;r->f[3]=rc.bottom;break;}
  case 2:c.surface->FillRectangle(PRectangle(r->f[0],r->f[1],r->f[2],r->f[3]),ColourRGBA(static_cast<unsigned>(r->i[0])));break;
  case 3:r->i[0]=t.PaintContents(c.surface,static_cast<bool>(r->i[0]));break;
  case 4:t.val=c.definition;break;
  case 5:t.font=*c.font;break;
  case 6:r->f[0]=c.surface->Height(t.font.get());break;
  case 7:r->f[0]=c.surface->InternalLeading(t.font.get());break;
  case 8:r->i[0]=t.wCallTip.Created();break;
  case 9:t.wCallTip.Destroy();break;
  case 10:t.wCallTip.InvalidateAll();break;
  case 11:t.highlight.start=static_cast<size_t>(r->i[0]);break;
  case 12:t.highlight.end=static_cast<size_t>(r->i[0]);break;
  case 13:t.inCallTipMode=static_cast<bool>(r->i[0]);break;
  case 14:t.posStartCallTip=c.pos;break;
  case 15:t.codePage=c.codePage;break;
  case 16:t.rectUp=PRectangle(r->f[0],r->f[1],r->f[2],r->f[3]);break;
  case 17:t.rectDown=PRectangle(r->f[0],r->f[1],r->f[2],r->f[3]);break;
  case 18:t.offsetMain=static_cast<int>(r->i[0]);break;
  case 19:t.lineHeight=static_cast<int>(r->i[0]);break;
  case 20:t.widthArrow=static_cast<int>(r->i[0]);break;
  case 21:t.clickPlace=static_cast<int>(r->i[0]);break;
  case 22:DrawArrow(c.surface,PRectangle(r->f[0],r->f[1],r->f[2],r->f[3]),static_cast<bool>(r->i[0]),t.colourBG,t.colourUnSel);break;
  case 30:r->state={t.highlight.start,t.highlight.end,t.posStartCallTip,t.lineHeight,t.offsetMain,t.tabSize,t.insetX,t.widthArrow,t.borderHeight,t.verticalOffset,t.codePage,t.clickPlace,t.above,t.useStyleCallTip,t.inCallTipMode,
    static_cast<unsigned>(t.colourBG.AsInteger()),static_cast<unsigned>(t.colourUnSel.AsInteger()),static_cast<unsigned>(t.colourSel.AsInteger()),static_cast<unsigned>(t.colourShade.AsInteger()),static_cast<unsigned>(t.colourLight.AsInteger()),
    {t.rectUp.left,t.rectUp.top,t.rectUp.right,t.rectUp.bottom},{t.rectDown.left,t.rectDown.top,t.rectDown.right,t.rectDown.bottom}};break;
  case 31:r->f[0]=c.point.x;r->f[1]=c.point.y;r->i[0]=c.textHeight;break;
  case 32:r->i[0]=notex_call_tip_ascent(c.surface->Ascent(t.font.get()),c.surface->InternalLeading(t.font.get()));break;
  case 34:r->text=reinterpret_cast<const unsigned char*>(t.val.data());r->length=t.val.size();break;
  case 35:r->f[0]=c.surface->WidthText(t.font.get(),{reinterpret_cast<const char*>(r->text),r->length});break;
  case 36:c.surface->DrawTextTransparent(PRectangle(r->f[0],r->f[1],r->f[2],r->f[3]),t.font.get(),static_cast<XYPOSITION>(r->i[0]),{reinterpret_cast<const char*>(r->text),r->length},ColourRGBA(notex_call_tip_text_colour(static_cast<bool>(r->i[1]),static_cast<unsigned>(t.colourSel.AsInteger()),static_cast<unsigned>(t.colourUnSel.AsInteger()))));break;
  case 37:c.ends.emplace(1);break;
  case 38:r->i[0]=c.ends->back();break;
  case 39:c.ends->push_back(static_cast<size_t>(r->i[0]));break;
  case 40:c.ends->erase(c.ends->begin());break;
  case 41:r->i[0]=c.ends->size();break;
  case 42:r->i[0]=(*c.ends)[static_cast<size_t>(r->i[0])];break;
  case 43:c.ends.reset();break;
  case 44:r->f[0]=c.surface->Descent(t.font.get());break;
  case 47:
#if defined(_MSC_VER)
   r->i[0]=1;
#else
   r->i[0]=0;
#endif
   break;
  default:return false;
  }
  return true;
 });
}

void CallTip::PaintCT(Surface *surface){NotexContext context{*this,surface,{}};NotexCallTipRequest r{};context.Run(0,r);}
int CallTip::PaintContents(Surface *surface,bool draw){NotexContext context{*this,surface,{}};NotexCallTipRequest r{};r.i[0]=draw;context.Run(6,r);return static_cast<int>(r.i[0]);}
void CallTip::MouseClick(Point point)noexcept{NotexContext context{*this};NotexCallTipRequest r{};r.f[0]=point.x;r.f[1]=point.y;context.Run(1,r);}
PRectangle CallTip::CallTipStart(Sci::Position pos,Point point,int textHeight,const char*definition,int codePage,Surface*surface,const std::shared_ptr<Font>&font){
 NotexContext context{*this,surface,{},definition,&font,pos,point,textHeight,codePage};NotexCallTipRequest r{};context.Run(2,r);return PRectangle(r.f[0],r.f[1],r.f[2],r.f[3]);
}
void CallTip::CallTipCancel()noexcept{NotexContext context{*this};NotexCallTipRequest r{};context.Run(3,r);}
void CallTip::SetHighlight(size_t start,size_t end){NotexContext context{*this};NotexCallTipRequest r{};r.i[0]=start;r.i[1]=end;context.Run(4,r);}

CallTip::CallTip()noexcept{
 const auto d=notex_call_tip_defaults();
 wCallTip={};inCallTipMode=d.inMode;posStartCallTip=d.pos;
 rectUp=PRectangle(d.up[0],d.up[1],d.up[2],d.up[3]);rectDown=PRectangle(d.down[0],d.down[1],d.down[2],d.down[3]);
 lineHeight=d.lineHeight;offsetMain=d.offset;tabSize=d.tab;above=d.above;useStyleCallTip=d.useStyle;
 insetX=d.inset;widthArrow=d.arrow;borderHeight=d.border;verticalOffset=d.vertical;
 colourBG=ColourRGBA(d.bg);colourUnSel=ColourRGBA(d.unselected);colourSel=ColourRGBA(d.selected);colourShade=ColourRGBA(d.shade);colourLight=ColourRGBA(d.light);codePage=d.code;clickPlace=d.click;
}

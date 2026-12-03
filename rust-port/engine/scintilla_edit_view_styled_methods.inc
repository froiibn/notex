namespace{
int WidthStyledText(Surface *surface,const ViewStyle &view,int offset,const char *text,const unsigned char *styles,size_t length){const StyledText styled(length,text,true,0,styles);StyledContext context{surface,&view,&styled,DrawPhase::none};NotexStyledRequest request;request.offset=offset;request.length=length;return RunStyled(context,0,request);}
}
namespace Scintilla::Internal{
int WidestLineWidth(Surface *surface,const ViewStyle &view,int offset,const StyledText &styled){StyledContext context{surface,&view,&styled,DrawPhase::none};NotexStyledRequest request;request.offset=offset;return RunStyled(context,1,request);}
void DrawStyledText(Surface *surface,const ViewStyle &view,int offset,PRectangle rectangle,const StyledText &styled,size_t start,size_t length,DrawPhase phase){StyledContext context{surface,&view,&styled,phase};NotexStyledRequest request;request.offset=offset;request.phase=static_cast<int>(phase);request.start=start;request.length=length;request.rect=rectangle;RunStyled(context,2,request);}
}
void EditView::UpdateMaxWidth(XYPOSITION width)noexcept{lineWidthMaxSeen=notex_edit_view_max_width(lineWidthMaxSeen,width);}

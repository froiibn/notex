namespace{
void DrawBlockCaret(Surface *surface,const EditModel &model,const ViewStyle &view,const LineLayout *line,int subline,int x,Sci::Position offset,Sci::Position position,PRectangle rectangle,ColourRGBA colour){BlockCaretContext context{surface,&model,&view,line};NotexBlockCaretRequest request;request.offset=offset;request.position=position;request.x=x;request.subline=subline;request.colour=static_cast<unsigned int>(colour.AsInteger());request.rect=rectangle;if(!notex_edit_view_block_caret(&context,BlockCaretCall,&request)&&context.error)std::rethrow_exception(context.error);}
}

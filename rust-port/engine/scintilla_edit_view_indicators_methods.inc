namespace{
void DrawIndicators(Surface *surface,const EditModel &model,const ViewStyle &view,const LineLayout *line,Sci::Line documentLine,int x,PRectangle rectangle,int subline,Sci::Position end,bool under,int minimum){NotexIndicatorsRequest request;request.line=documentLine;request.x=x;request.rect=rectangle;request.subline=subline;request.end=end;request.flags=under;request.minimum=minimum;IndicatorsContext context{surface,&model,&view,line,&request};if(!notex_edit_view_indicators(&context,IndicatorsCall,&request)&&context.error)std::rethrow_exception(context.error);}
}

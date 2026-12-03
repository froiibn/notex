namespace{
void DrawFoldLines(Surface *surface,const EditModel &model,const ViewStyle &view,const LineLayout *line,Sci::Line documentLine,PRectangle rectangle,int subline){NotexFoldLinesRequest request;request.line=documentLine;request.subline=subline;request.rect=rectangle;FoldLinesContext context{surface,&model,&view,line,&request};if(!notex_edit_view_fold_lines(&context,FoldLinesCall,&request)&&context.error)std::rethrow_exception(context.error);}
}

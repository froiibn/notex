namespace{
void LayoutSegments(IPositionCache *cache,Surface *surface,const ViewStyle &view,LineLayout *line,const std::vector<TextSegment> &segments,std::atomic<uint32_t> &next,const bool unicode,const bool multi){
 MeasureContext context;context.cache=cache;context.surface=surface;context.view=&view;context.line=line;context.segments=&segments;context.next=&next;
 MeasureFailure(context,notex_edit_view_measure(&context,MeasureCall,unicode,multi));
}
}
void EditView::UpdateBidiData(const EditModel &model,const ViewStyle &view,LineLayout *line){
 MeasureContext context;context.model=&model;context.view=&view;context.line=line;
 MeasureFailure(context,notex_edit_view_bidi(&context,MeasureCall));
}

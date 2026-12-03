void EditView::LayoutLine(const EditModel &model,Surface *surface,const ViewStyle &view,LineLayout *line,int width,bool multi){
 LayoutContext context{this,&model,surface,&view,line};
 if(!notex_edit_view_layout(&context,LayoutCall,line!=nullptr,width,multi)&&context.error)std::rethrow_exception(context.error);
}

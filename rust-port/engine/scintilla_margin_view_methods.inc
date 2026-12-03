void MarginView::RefreshPixMaps(Surface *surface,const ViewStyle &view) {MarginContext context{this,surface,&view};RunMargin(context,0,0);}
void MarginView::PaintOneMargin(Surface *surface,PRectangle rectangle,PRectangle one,const MarginStyle &style,const EditModel &model,const ViewStyle &view) const {
	MarginContext context{const_cast<MarginView *>(this),surface,&view,&model,&style,rectangle};RunMargin(context,1,0,rectangle,one);
}
void MarginView::PaintMargin(Surface *surface,Sci::Line topLine,PRectangle rectangle,PRectangle margin,const EditModel &model,const ViewStyle &view) {
	MarginContext context{this,surface,&view,&model,nullptr,rectangle};RunMargin(context,2,topLine,rectangle,margin);
}

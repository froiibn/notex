namespace Scintilla::Internal {
bool ValidStyledText(const ViewStyle &view,size_t offset,const StyledText &text)noexcept{return notex_edit_view_valid_styled(text.multipleStyles,offset,text.style,text.styles,text.length,view.styles.size());}
void DrawTextNoClipPhase(Surface *surface,PRectangle rectangle,const Style &style,XYPOSITION baseline,std::string_view text,DrawPhase phase){
	const Font *font=style.font.get();
	switch(notex_edit_view_text_phase(static_cast<int>(phase))){
	case 1:surface->DrawTextNoClip(rectangle,font,baseline,text,style.fore,style.back);break;
	case 2:surface->FillRectangleAligned(rectangle,Fill(style.back));break;
	case 3:surface->DrawTextTransparent(rectangle,font,baseline,text,style.fore);break;
	default:break;
	}
}
}
bool EditView::SetTwoPhaseDraw(bool two)noexcept{const auto value=static_cast<PhasesDraw>(notex_edit_view_scalar(1,two,0));const bool changed=notex_edit_view_scalar(0,static_cast<int>(phasesDraw),static_cast<int>(value))!=0;phasesDraw=value;return changed;}
bool EditView::SetPhasesDraw(int phase)noexcept{const bool changed=notex_edit_view_scalar(0,static_cast<int>(phasesDraw),phase)!=0;phasesDraw=static_cast<PhasesDraw>(phase);return changed;}
bool EditView::LinesOverlap()const noexcept{return notex_edit_view_scalar(2,static_cast<int>(phasesDraw),0)!=0;}
void EditView::SetLayoutThreads(unsigned int threads)noexcept{maxLayoutThreads=static_cast<unsigned int>(notex_edit_view_scalar(3,threads,std::thread::hardware_concurrency()));}
XYPOSITION EditView::NextTabstopPos(Sci::Line line,XYPOSITION x,XYPOSITION width)const noexcept{const int next=GetNextTabstop(line,notex_edit_view_tab_query(x,tabWidthMinimumPixels));return notex_edit_view_next_tab(x,width,tabWidthMinimumPixels,next);}
bool EditView::ClearTabstops(Sci::Line line)noexcept{if(!notex_edit_view_scalar(4,static_cast<bool>(ldTabstops),0))return false;return ldTabstops->ClearTabstops(line);}
bool EditView::AddTabstop(Sci::Line line,int x){if(notex_edit_view_scalar(5,static_cast<bool>(ldTabstops),0))ldTabstops=std::make_unique<LineTabstops>();if(!notex_edit_view_scalar(4,static_cast<bool>(ldTabstops),0))return false;return ldTabstops->AddTabstop(line,x);}
int EditView::GetNextTabstop(Sci::Line line,int x)const noexcept{if(!notex_edit_view_scalar(4,static_cast<bool>(ldTabstops),0))return 0;return ldTabstops->GetNextTabstop(line,x);}
void EditView::LinesAddedOrRemoved(Sci::Line line,Sci::Line added){EditStateContext context{this};CheckEditState(context,notex_edit_view_lines(&context,static_cast<bool>(ldTabstops),line,added,EditStateCall));}
void EditView::RefreshPixMaps(Surface *surface,const ViewStyle &view){EditStateContext context{this,surface,nullptr,&view};CheckEditState(context,notex_edit_view_pixmaps(&context,EditStateCall));}
void EditView::CalculateSingles(const EditModel &model,Surface *surface,const ViewStyle &view,bool multiThreaded){EditStateContext context{this,surface,&model,&view,multiThreaded};CheckEditState(context,notex_edit_view_singles(&context,singles,std::size(singles),EditStateCall));}
std::shared_ptr<LineLayout> EditView::RetrieveLineLayout(Sci::Line line,const EditModel &model){
	const Sci::Position start=model.pdoc->LineStart(line);const Sci::Position end=model.pdoc->LineStart(notex_edit_view_scalar(6,line,0));
	PLATFORM_ASSERT(end>=start);
	const Sci::Line caret=model.pdoc->SciLineFromPosition(model.sel.MainCaret());
	return llc.Retrieve(line,caret,static_cast<int>(notex_edit_view_scalar(7,start,end)),model.pdoc->GetStyleClock(),notex_edit_view_scalar(6,model.LinesOnScreen(),0),model.pdoc->LinesTotal());
}
namespace {char CaseForce(Style::CaseForce force,char ch,char previous)noexcept{return notex_edit_view_case_force(static_cast<int>(force),ch,previous);}}

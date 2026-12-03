struct NotexEditStateValue {ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
static_assert(sizeof(NotexEditStateValue)==64 && sizeof(XWidth)==sizeof(float) && Representation::maxLength==200);
extern "C" {
using NotexEditStateCall=bool (*)(void *,unsigned int,size_t,NotexEditStateValue *)noexcept;
bool notex_edit_view_valid_styled(bool,size_t,size_t,const unsigned char *,size_t,size_t)noexcept;
int notex_edit_view_text_phase(int)noexcept;
ptrdiff_t notex_edit_view_scalar(unsigned int,ptrdiff_t,ptrdiff_t)noexcept;
int notex_edit_view_tab_query(double,int)noexcept;
double notex_edit_view_next_tab(double,double,int,int)noexcept;
char notex_edit_view_case_force(int,char,char)noexcept;
bool notex_edit_view_lines(void *,bool,ptrdiff_t,ptrdiff_t,NotexEditStateCall)noexcept;
bool notex_edit_view_pixmaps(void *,NotexEditStateCall)noexcept;
bool notex_edit_view_singles(void *,float *,size_t,NotexEditStateCall)noexcept;
}
namespace {
char CaseForce(Style::CaseForce,char,char)noexcept;
struct EditStateContext {
	EditView *self;
	Surface *surface=nullptr;
	const EditModel *model=nullptr;
	const ViewStyle *view=nullptr;
	bool multiThreaded=false;
	const Representation *representation=nullptr;
	std::exception_ptr error;
};
bool EditStateCall(void *opaque,unsigned int operation,size_t index,NotexEditStateValue *value)noexcept {
	auto &context=*static_cast<EditStateContext *>(opaque);auto &self=*context.self;
	try{
		switch(operation){
		case 0:value->integer=static_cast<int>(self.singlesState);break;
		case 1:value->integer=context.view->styles.size();break;
		case 2:value->integer=context.view->styles[index].visible;break;
		case 3:self.singlesState=static_cast<EditView::SinglesState>(index);break;
		case 4:{const char ch=static_cast<char>(index);context.representation=context.model->reprs->GetRepresentation(std::string_view(&ch,1));value->integer=context.representation!=nullptr;break;}
		case 5:self.posCache->MeasureWidths(context.surface,*context.view,StyleControlChar,true,context.representation->stringRep,static_cast<XYPOSITION *>(value->data),context.multiThreaded);break;
		case 6:value->integer=context.representation->stringRep.length();break;
		case 7:value->integer=static_cast<int>(context.representation->appearance);break;
		case 8:value->integer=context.view->ctrlCharPadding;break;
		case 9:value->integer=self.pixmapIndentGuide&&self.pixmapIndentGuideHighlight;break;
		case 10:value->integer=context.view->lineHeight;break;
		case 11:if(index==0)self.pixmapIndentGuide=context.surface->AllocatePixMap(1,static_cast<int>(value->integer));else self.pixmapIndentGuideHighlight=context.surface->AllocatePixMap(1,static_cast<int>(value->integer));break;
		case 12:if(index==0)self.pixmapIndentGuide->FillRectangle(value->rect,ColourRGBA(static_cast<int>(value->integer)));else self.pixmapIndentGuideHighlight->FillRectangle(value->rect,ColourRGBA(static_cast<int>(value->integer)));break;
		case 13:value->integer=static_cast<uint32_t>((value->integer?context.view->styles[index].fore:context.view->styles[index].back).AsInteger());break;
		case 14:if(index==0)self.pixmapIndentGuide->FlushDrawing();else self.pixmapIndentGuideHighlight->FlushDrawing();break;
		case 15:self.ldTabstops->InsertLine(value->integer);break;
		case 16:self.ldTabstops->RemoveLine(value->integer);break;
		default:throw std::logic_error("edit-view state binding");
		}
		return true;
	}catch(...){context.error=std::current_exception();return false;}
}
void CheckEditState(EditStateContext &context,bool success){if(!success){if(context.error)std::rethrow_exception(context.error);throw std::logic_error("edit-view state policy");}}
}

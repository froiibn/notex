struct NotexHitValue{ptrdiff_t integer=0;double real=0;PRectangle rect{};void *data=nullptr;size_t length=0;};
struct NotexHitRequest{ptrdiff_t position=0,space=0,line=0,top=0;double x=0,y=0;unsigned int flags=0;PRectangle client{};};
struct NotexHitResult{ptrdiff_t position=0,space=0,start=0,end=0;double x=0,y=0;};
static_assert(sizeof(NotexHitValue)==64&&sizeof(NotexHitRequest)==88&&sizeof(NotexHitResult)==48);
extern "C"{using NotexHitCall=bool (*)(void *,unsigned int,size_t,NotexHitValue *)noexcept;bool notex_edit_view_hit(void *,unsigned int,const NotexHitRequest *,NotexHitCall,NotexHitResult *)noexcept;}
namespace{
struct HitContext{
	EditView *self;const EditModel *model;const ViewStyle *view;Surface *surface;
	std::shared_ptr<LineLayout> line;
	std::optional<ScreenLine> screen;
	std::unique_ptr<IScreenLineLayout> screenLayout;
	std::exception_ptr error;
};
bool HitCall(void *opaque,unsigned int operation,size_t index,NotexHitValue *value)noexcept{
	auto &context=*static_cast<HitContext *>(opaque);
	try{
		switch(operation){
		case 0:value->integer=context.model->pdoc->SciLineFromPosition(value->integer);break;
		case 1:value->integer=context.model->pdoc->LineStart(value->integer);break;
		case 2:value->integer=context.model->pcs->DisplayFromDoc(value->integer);break;
		case 3:value->integer=context.model->pcs->DocFromDisplay(value->integer);break;
		case 4:context.line=context.self->RetrieveLineLayout(value->integer,*context.model);value->integer=static_cast<bool>(context.line);break;
		case 5:value->integer=context.surface!=nullptr;break;
		case 6:context.self->LayoutLine(*context.model,context.surface,*context.view,context.line.get(),context.model->wrapWidth);break;
		case 7:{const Point point=context.line->PointFromPosition(static_cast<int>(value->integer),context.view->lineHeight,static_cast<PointEnd>(value->length));value->rect.left=point.x;value->real=point.y;break;}
		case 8:value->integer=context.model->BidirectionalEnabled();break;
		case 9:context.self->UpdateBidiData(*context.model,*context.view,context.line.get());break;
		case 10:value->integer=context.line->SubLineFromPosition(static_cast<int>(value->integer),static_cast<PointEnd>(value->length));break;
		case 11:value->integer=context.line->LineStart(static_cast<int>(value->integer));break;
		case 12:{const Range range=context.line->SubLineRange(static_cast<int>(value->integer),LineLayout::Scope::visibleOnly);value->integer=range.start;value->length=static_cast<size_t>(range.end);break;}
		case 13:context.screen.emplace(context.line.get(),static_cast<int>(value->integer),*context.view,value->real,context.self->tabWidthMinimumPixels);context.screenLayout=context.surface->Layout(&*context.screen);break;
		case 14:value->real=context.screenLayout->XFromPosition(static_cast<size_t>(value->integer));break;
		case 15:value->integer=static_cast<ptrdiff_t>(context.screenLayout->PositionFromX(value->real,value->integer!=0));break;
		case 16:context.screenLayout.reset();context.screen.reset();break;
		case 17:value->real=context.line->GetPosition(value->integer);break;
		case 18:value->real=context.view->styles[context.line->EndLineStyle()].spaceWidth;break;
		case 19:
			switch(index){
			case 0:value->integer=context.view->lineHeight;break;
			case 1:value->integer=context.view->textStart;break;
			case 2:value->integer=context.model->xOffset;break;
			case 3:value->integer=context.model->pdoc->LinesTotal();break;
			case 4:value->integer=context.model->pdoc->Length();break;
			case 5:value->integer=context.line->lines;break;
			case 6:value->real=context.line->wrapIndent;break;
			case 7:value->integer=context.line->numCharsInLine;break;
			case 8:value->integer=context.line->numCharsBeforeEOL;break;
			default:throw std::logic_error("hit-test field");
			}break;
		case 20:if(index==0)value->integer=context.model->pdoc->MovePositionOutsideChar(value->integer,1);else value->integer=context.model->pdoc->MovePositionOutsideChar(value->integer,-1,false);break;
		case 21:value->integer=context.line->FindPositionFromX(value->real,Range(value->integer,static_cast<Sci::Position>(value->length)),index!=0);break;
		default:throw std::logic_error("hit-test binding");
		}
		return true;
	}catch(...){context.error=std::current_exception();return false;}
}
NotexHitResult RunHit(HitContext &context,unsigned int operation,const NotexHitRequest &request){NotexHitResult result;if(!notex_edit_view_hit(&context,operation,&request,HitCall,&result)){if(context.error)std::rethrow_exception(context.error);throw std::logic_error("hit-test policy");}return result;}
}

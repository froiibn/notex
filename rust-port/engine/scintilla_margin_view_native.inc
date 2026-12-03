// Surface/Document/STL ownership and typed calls only. Rust controls rendering.
struct NotexMarginValue { ptrdiff_t integer=0; double real=0; PRectangle rect{}; void *data=nullptr; size_t length=0; };
static_assert(sizeof(PRectangle)==4*sizeof(double) && std::is_standard_layout_v<PRectangle>);
static_assert(sizeof(NotexMarginValue)==64);
extern "C" {
using NotexMarginCall=bool (*)(void *,unsigned int,size_t,NotexMarginValue *) noexcept;
bool notex_margin_view_run(void *,unsigned int,ptrdiff_t,const PRectangle *,const PRectangle *,NotexMarginCall) noexcept;
}
namespace {
struct MarginContext {
	MarginView *self;
	Surface *surface;
	const ViewStyle *view;
	const EditModel *model=nullptr;
	const MarginStyle *one=nullptr;
	PRectangle rectangle{};
	StyledText styled{0,nullptr,false,0,nullptr};
	std::exception_ptr error;
};
static ptrdiff_t MarginColour(const ColourOptional &colour) noexcept { return colour ? (ptrdiff_t{1}<<32)|static_cast<uint32_t>(colour->AsInteger()) : 0; }
static bool MarginCall(void *opaque,unsigned int operation,size_t index,NotexMarginValue *value) noexcept {
	auto &context=*static_cast<MarginContext *>(opaque);
	const auto &view=*context.view;
	try {
		switch(operation) {
		case 0: {const Point origin=context.model->GetVisibleOriginInMain();value->real=origin.y;value->rect.left=origin.x;break;}
		case 1:value->integer=context.model->TopLineOfMain();break;
		case 2:value->integer=view.lineHeight;break;
		case 3:value->integer=context.one->mask;break;
		case 4:value->integer=static_cast<int>(context.one->style);break;
		case 5:value->integer=context.model->pcs->DocFromDisplay(value->integer);break;
		case 6:value->integer=static_cast<int>(context.model->pdoc->GetFoldLevel(value->integer));break;
		case 7:value->integer=context.model->pcs->LinesDisplayed();break;
		case 9:value->integer=context.model->pcs->DisplayFromDoc(value->integer);break;
		case 10:value->integer=context.model->pcs->DisplayLastFromDoc(value->integer);break;
		case 11:value->integer=context.model->GetMark(value->integer);break;
		case 12:value->integer=view.maskDrawWrapped;break;
		case 13:value->integer=context.model->pcs->GetExpanded(value->integer);break;
		case 14:value->integer=static_cast<int>(view.markers[index].markType);break;
		case 15: {
			const auto &highlight=context.self->highlightDelimiter;const Sci::Line line=value->integer;
			value->integer=static_cast<int>(highlight.IsFoldBlockHighlighted(line))|(static_cast<int>(highlight.IsBodyOfFoldBlock(line))<<1)|
				(static_cast<int>(highlight.IsHeadOfFoldBlock(line))<<2)|(static_cast<int>(highlight.IsTailOfFoldBlock(line))<<3);
			break;
		}
		case 16:value->integer=static_cast<int>(context.model->foldFlags);break;
		case 17:value->integer=context.model->pdoc->GetLineState(value->integer);break;
		case 18:value->integer=view.marginNumberPadding;break;
		case 19:value->real=context.surface->WidthText(view.styles[StyleLineNumber].font.get(),std::string_view(static_cast<const char *>(value->data),value->length));break;
		case 20:DrawTextNoClipPhase(context.surface,value->rect,view.styles[StyleLineNumber],value->real,std::string_view(static_cast<const char *>(value->data),value->length),DrawPhase::all);break;
		case 21:value->real=view.maxAscent;break;
		case 22:value->integer=static_cast<int>(view.wrap.visualFlags);break;
		case 23:value->integer=context.self->wrapMarkerPaddingRight;break;
		case 24:value->real=view.styles[StyleLineNumber].aveCharWidth;break;
		case 25:value->integer=context.self->customDrawWrapMarker!=nullptr;break;
		case 26:DrawWrapMarker(context.surface,value->rect,false,view.styles[StyleLineNumber].fore);break;
		case 27:context.self->customDrawWrapMarker(context.surface,value->rect,false,view.styles[StyleLineNumber].fore);break;
		case 28:context.styled=context.model->pdoc->MarginStyledText(value->integer);value->integer=context.styled.text!=nullptr;break;
		case 29:value->integer=ValidStyledText(view,view.marginStyleOffset,context.styled);break;
		case 30:value->integer=context.styled.StyleAt(0);break;
		case 31:value->integer=view.marginStyleOffset;break;
		case 32:value->integer=static_cast<uint32_t>(view.styles[index].back.AsInteger());break;
		case 33:context.surface->FillRectangle(value->rect,ColourRGBA(static_cast<int>(value->integer)));break;
		case 34:value->integer=WidestLineWidth(context.surface,view,view.marginStyleOffset,context.styled);break;
		case 35:DrawStyledText(context.surface,view,view.marginStyleOffset,value->rect,context.styled,0,context.styled.length,DrawPhase::all);break;
		case 36:value->integer=context.model->pdoc->AnnotationLines(value->integer);break;
		case 37:view.markers[index].Draw(context.surface,value->rect,view.styles[StyleLineNumber].font.get(),static_cast<LineMarker::FoldPart>(value->integer),context.one->style);break;
		case 38:value->integer=view.ms.size();break;
		case 39:context.one=&view.ms[index];value->integer=static_cast<int>(context.one->style);value->real=context.one->width;value->rect.left=static_cast<uint32_t>(context.one->mask);value->rect.right=static_cast<uint32_t>(context.one->back.AsInteger());break;
		case 40:value->integer=static_cast<uint32_t>(view.styles[StyleDefault].back.AsInteger());break;
		case 41:value->integer=static_cast<uint32_t>(view.styles[StyleDefault].fore.AsInteger());break;
		case 42:value->integer=static_cast<uint32_t>(view.styles[StyleLineNumber].back.AsInteger());break;
		case 43:context.surface->FillRectangle(value->rect,value->integer ? *context.self->pixmapSelPattern : *context.self->pixmapSelPatternOffset1);break;
		case 44:value->integer=context.self->highlightDelimiter.IsEnabled();break;
		case 45:value->integer=context.model->LinesOnScreen();break;
		case 46:value->integer=context.model->sel.MainCaret();break;
		case 47:value->integer=context.model->pdoc->SciLineFromPosition(value->integer);break;
		case 48:context.model->pdoc->GetHighlightDelimiters(context.self->highlightDelimiter,value->integer,static_cast<Sci::Line>(index));break;
		case 49:context.self->PaintOneMargin(context.surface,context.rectangle,value->rect,view.ms[index],*context.model,view);break;
		case 50:value->integer=context.self->pixmapSelPattern&&context.self->pixmapSelPatternOffset1;break;
		case 51:if(index==0)context.self->pixmapSelPattern=context.surface->AllocatePixMap(8,8);else context.self->pixmapSelPatternOffset1=context.surface->AllocatePixMap(8,8);break;
		case 52:if(index==0)context.self->pixmapSelPattern->FillRectangle(value->rect,ColourRGBA(static_cast<int>(value->integer)));else context.self->pixmapSelPatternOffset1->FillRectangle(value->rect,ColourRGBA(static_cast<int>(value->integer)));break;
		case 53:if(index==0)context.self->pixmapSelPattern->FlushDrawing();else context.self->pixmapSelPatternOffset1->FlushDrawing();break;
		case 54:value->integer=static_cast<uint32_t>(view.selbar.AsInteger());break;
		case 55:value->integer=static_cast<uint32_t>(view.selbarlight.AsInteger());break;
		case 56:value->integer=MarginColour(view.foldmarginColour);break;
		case 57:value->integer=MarginColour(view.foldmarginHighlightColour);break;
		case 58:PLATFORM_ASSERT(value->integer<context.model->pcs->LinesDisplayed());break;
		case 59:PLATFORM_ASSERT(value->integer==0||context.model->pcs->GetVisible(value->integer));break;
		default:throw std::logic_error("margin native binding");
		}
		return true;
	}catch(...){context.error=std::current_exception();return false;}
}
static void RunMargin(MarginContext &context,unsigned int operation,Sci::Line topLine,PRectangle rectangle=PRectangle(),PRectangle margin=PRectangle()) {
	if(!notex_margin_view_run(&context,operation,topLine,&rectangle,&margin,MarginCall)) {
		if(context.error)std::rethrow_exception(context.error);
		throw std::logic_error("margin policy failure");
	}
}
}

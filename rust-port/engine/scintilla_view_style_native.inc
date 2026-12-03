// Native object, Font/Surface and public STL-container ABI. Rust controls passes.
struct NotexViewValue { ptrdiff_t integer = 0; double real = 0; void *data = nullptr; };
extern "C" {
using NotexViewCall = bool (*)(void *, unsigned int, size_t, NotexViewValue *) noexcept;
bool notex_view_style_run(void *, unsigned int, ptrdiff_t, ptrdiff_t, NotexViewCall, NotexViewValue *) noexcept;
ptrdiff_t notex_view_style_scalar(unsigned int, ptrdiff_t, ptrdiff_t) noexcept;
bool notex_view_font_realise(void *, int, int, bool, NotexViewCall) noexcept;
}
static_assert(MarkerMax == 31 && StyleDefault == 32 && StyleCallTip == 38 && FontSizeMultiplier == 100);
static_assert(static_cast<int>(MarkerSymbol::Empty) == 5 && static_cast<int>(MarkerSymbol::Background) == 22 &&
	static_cast<int>(MarkerSymbol::Pixmap) == 25 && static_cast<int>(MarkerSymbol::Underline) == 29 &&
	static_cast<int>(MarkerSymbol::RgbaImage) == 30 && static_cast<int>(MarkerSymbol::Bar) == 33);
static_assert(static_cast<int>(Layer::Base) == 0 && static_cast<int>(Element::CaretLineBack) == 50 &&
	static_cast<int>(Element::WhiteSpace) == 60 && static_cast<int>(Element::WhiteSpaceBack) == 61);
static_assert(static_cast<int>(IndicatorStyle::TextFore) == 17 && static_cast<int>(IndicatorStyle::ExplorerLink) == 23);

namespace {
struct ViewContext {
	ViewStyle *view;
	Surface *surface = nullptr;
	FontMap *fonts = nullptr;
	UniqueStringSet *names = nullptr;
	const FontSpecification *specification = nullptr;
	FontMap::iterator currentFont{};
	FontRealised *resultFont = nullptr;
	std::exception_ptr error;
};
static NotexViewValue RunView(ViewContext &, unsigned int, ptrdiff_t=0, ptrdiff_t=0, double=0);
static FontRealised *FindViewFont(ViewContext &context, const FontSpecification &specification) {
	ViewContext nested{context.view, context.surface, context.fonts};
	nested.specification = &specification;
	RunView(nested, 27);
	return nested.resultFont;
}
static void CreateViewFont(ViewContext &context, const FontSpecification &specification) {
	ViewContext nested{context.view, context.surface, context.fonts};
	nested.specification = &specification;
	RunView(nested, 26);
}
static ptrdiff_t EncodeViewColour(const ViewStyle::ElementMap &elements, Element element) {
	const auto found = elements.find(element);
	if (found == elements.end()) return 0;
	return (ptrdiff_t{1} << 33) | (found->second ? (ptrdiff_t{1} << 32) | static_cast<uint32_t>(found->second->AsInteger()) : 0);
}
static bool ViewCall(void *opaque, unsigned int operation, size_t index, NotexViewValue *value) noexcept {
	auto &context = *static_cast<ViewContext *>(opaque);
	auto &view = *context.view;
	try {
		switch (operation) {
		case 0:
			switch (index) {
			case 0: value->integer = view.ms.size(); break;
			case 1: value->integer = view.markers.size(); break;
			case 2: value->integer = view.styles.size(); break;
			case 3: value->integer = view.indicators.size(); break;
			case 4: value->integer = view.marginInside; break;
			case 5: value->integer = view.leftMarginWidth; break;
			case 6: value->integer = view.fixedColumnWidth; break;
			case 7: value->integer = view.lineHeight; break;
			case 8: value->integer = view.caretLine.frame; break;
			case 9: value->integer = view.caretLine.alwaysShow; break;
			case 10: value->integer = static_cast<int>(view.caretLine.layer); break;
			case 11: value->integer = static_cast<int>(view.selection.layer); break;
			case 12: value->integer = static_cast<int>(view.viewWhitespace); break;
			case 13: value->integer = view.maskInLine; break;
			case 14: value->integer = view.autocStyle; break;
			case 15: value->integer = view.extraAscent; break;
			case 16: value->integer = view.extraDescent; break;
			case 17: value->integer = view.controlCharSymbol; break;
			case 20: value->integer = context.fonts->size(); break;
			default: throw std::logic_error("view integer field");
			}
			break;
		case 1:
			switch (index) {
			case 6: view.fixedColumnWidth = static_cast<int>(value->integer); break;
			case 7: view.lineHeight = static_cast<int>(value->integer); break;
			case 13: view.maskInLine = static_cast<int>(value->integer); break;
			case 22: view.maskDrawInText = static_cast<int>(value->integer); break;
			case 23: view.maskDrawWrapped = static_cast<int>(value->integer); break;
			case 24: view.textStart = static_cast<int>(value->integer); break;
			case 25: view.indicatorsDynamic = value->integer != 0; break;
			case 26: view.indicatorsSetFore = value->integer != 0; break;
			case 27: view.someStylesProtected = value->integer != 0; break;
			case 28: view.someStylesForceCase = value->integer != 0; break;
			case 29: view.largestMarkerHeight = static_cast<int>(value->integer); break;
			case 30: view.lineOverlap = static_cast<int>(value->integer); break;
			default: throw std::logic_error("view integer destination");
			}
			break;
		case 2:
			switch (index) {
			case 0: value->real = view.maxAscent; break;
			case 1: value->real = view.maxDescent; break;
			case 2: value->real = view.aveCharWidth; break;
			case 3: value->real = view.spaceWidth; break;
			default: throw std::logic_error("view float field");
			}
			break;
		case 3:
			switch (index) {
			case 0: view.maxAscent = value->real; break;
			case 1: view.maxDescent = value->real; break;
			case 2: view.aveCharWidth = value->real; break;
			case 3: view.spaceWidth = value->real; break;
			case 4: view.tabWidth = value->real; break;
			case 5: view.controlCharWidth = value->real; break;
			default: throw std::logic_error("view float destination");
			}
			break;
		case 4: value->integer = view.ms[index].mask; value->real = view.ms[index].width; break;
		case 5: value->integer = static_cast<int>(view.markers[index].markType); break;
		case 6: value->integer = static_cast<int>(view.markers[index].layer); break;
		case 7: value->integer = static_cast<uint32_t>(view.markers[index].back.AsInteger()); break;
		case 8:
			if (value->integer == 25) value->integer = view.markers[index].pxpm ? view.markers[index].pxpm->GetHeight() : 0;
			else value->integer = view.markers[index].image ? view.markers[index].image->GetHeight() : 0;
			break;
		case 9: value->integer = static_cast<int>(view.styles[index].visible) | (static_cast<int>(view.styles[index].changeable) << 1) | (static_cast<int>(view.styles[index].caseForce) << 2); value->real = view.styles[index].ascent; break;
		case 10: value->real = view.styles[index].descent; break;
		case 11: value->real = view.styles[index].aveCharWidth; break;
		case 12: value->real = view.styles[index].spaceWidth; break;
		case 13: value->integer = static_cast<ptrdiff_t>(static_cast<uint32_t>(view.indicators[index].sacNormal.style) | (uint64_t{static_cast<uint32_t>(view.indicators[index].sacHover.style)} << 32)); break;
		case 14: value->integer = static_cast<ptrdiff_t>(static_cast<uint32_t>(view.indicators[index].sacNormal.fore.AsInteger()) | (uint64_t{static_cast<uint32_t>(view.indicators[index].sacHover.fore.AsInteger())} << 32)); break;
		case 15: value->integer = EncodeViewColour(view.elementColours, static_cast<Element>(index)); break;
		case 16: value->integer = EncodeViewColour(view.elementBaseColours, static_cast<Element>(index)); break;
		case 17: view.elementColours[static_cast<Element>(index)] = ColourRGBA(static_cast<int>(value->integer)); break;
		case 18: view.elementColours.erase(static_cast<Element>(index)); break;
		case 19: view.elementBaseColours[static_cast<Element>(index)] = ColourRGBA(static_cast<int>(value->integer)); break;
		case 20: value->integer = view.elementAllowsTranslucent.count(static_cast<Element>(index)); break;
		case 21: value->integer = view.theMultiEdge[index].column; break;
		case 22: value->integer = view.theMultiEdge.size(); break;
		case 23: view.theMultiEdge.insert(view.theMultiEdge.begin() + index, EdgeProperties(static_cast<int>(value->integer), ColourRGBA(static_cast<int>(static_cast<uint32_t>(value->real))))); break;
		case 24: view.styles.resize(index); break;
		case 25: view.styles[index] = view.styles[StyleDefault]; break;
		case 26: view.styles[index].extraFontFlag = view.extraFontFlag; break;
		case 27: context.fonts->clear(); break;
		case 28: view.selbar = Platform::Chrome(); view.selbarlight = Platform::ChromeHighlight(); break;
		case 29: CreateViewFont(context, view.styles[index]); break;
		case 30: {
			const auto found = context.fonts->find(*context.specification);
			value->integer = found != context.fonts->end();
			context.resultFont = found == context.fonts->end() ? nullptr : found->second.get();
			break;
		}
		case 31: (*context.fonts)[*context.specification] = std::make_unique<FontRealised>(); break;
		case 32: context.resultFont = context.fonts->begin()->second.get(); break;
		case 33:
			if (index == 0) context.currentFont = context.fonts->begin();
			context.currentFont->second->Realise(*context.surface, view.zoomLevel, view.technology, context.currentFont->first, view.localeName.c_str());
			++context.currentFont;
			break;
		case 34: { const FontRealised *font = FindViewFont(context, view.styles[index]); view.styles[index].Copy(font->font, font->measurements); break; }
		case 35: { const char symbol[2] = {static_cast<char>(view.controlCharSymbol), '\0'}; value->real = context.surface->WidthText(view.styles[StyleControlChar].font.get(), symbol); break; }
		case 36: view.styles[StyleLineNumber].back = Platform::Chrome(); view.styles[StyleCallTip].back = white; view.styles[StyleCallTip].fore = ColourRGBA::Grey(0x80); break;
		case 37: view.styles[index].fontName = context.names->Save(view.styles[index].fontName); break;
		case 38: value->integer = static_cast<uint32_t>(view.styles[index].fore.AsInteger()); break;
		case 39: value->integer = context.specification->fontName != nullptr; break;
		default: throw std::logic_error("view native binding");
		}
		return true;
	} catch (...) { context.error = std::current_exception(); return false; }
}
static NotexViewValue RunView(ViewContext &context, unsigned int operation, ptrdiff_t first, ptrdiff_t second, double real) {
	NotexViewValue result{0, real, nullptr};
	if (!notex_view_style_run(&context, operation, first, second, ViewCall, &result)) {
		if (context.error) std::rethrow_exception(context.error);
		throw std::logic_error("view policy failure");
	}
	return result;
}
static void CopyViewFontNames(ViewStyle &view, UniqueStringSet &names) { ViewContext context{&view}; context.names = &names; RunView(context, 24); }
struct FontContext {
	FontRealised *realised;
	Surface *surface;
	const FontSpecification *specification;
	Technology technology;
	const char *locale;
	std::exception_ptr error;
};
static bool FontCall(void *opaque, unsigned int operation, size_t, NotexViewValue *value) noexcept {
	auto &context = *static_cast<FontContext *>(opaque);
	auto &realised = *context.realised;
	auto &measurements = realised.measurements;
	auto &surface = *context.surface;
	try {
		switch (operation) {
		case 0: measurements.sizeZoomed = static_cast<int>(value->integer); break;
		case 1: value->integer = surface.DeviceHeightFont(static_cast<int>(value->integer)); break;
		case 2: {
			const auto &specification = *context.specification;
			const FontParameters parameters(specification.fontName, value->real, specification.weight, specification.italic, specification.extraFontFlag,
				context.technology, specification.characterSet, context.locale, specification.stretch);
			realised.font = Font::Allocate(parameters);
			break;
		}
		case 3: value->real = surface.Ascent(realised.font.get()); break;
		case 4: measurements.ascent = value->real; break;
		case 5: value->real = surface.Descent(realised.font.get()); break;
		case 6: measurements.descent = value->real; break;
		case 7: value->real = surface.InternalLeading(realised.font.get()); break;
		case 8: measurements.capitalHeight = value->real; break;
		case 9: value->real = surface.AverageCharWidth(realised.font.get()); break;
		case 10: measurements.aveCharWidth = value->real; measurements.monospaceCharacterWidth = value->real; break;
		case 11: value->real = surface.WidthText(realised.font.get(), " "); break;
		case 12: measurements.spaceWidth = value->real; break;
		case 13: {
			constexpr std::string_view graphic("Ayfi"
				" !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~");
			static_assert(graphic.length() == 99);
			if (value->integer != 99) throw std::logic_error("monospace buffer length");
			surface.MeasureWidthsUTF8(realised.font.get(), graphic, static_cast<XYPOSITION *>(value->data));
			break;
		}
		case 14: measurements.monospaceASCII = value->integer != 0; break;
		case 15: measurements.monospaceCharacterWidth = value->real; break;
		default: throw std::logic_error("font native binding");
		}
		return true;
	} catch (...) { context.error = std::current_exception(); return false; }
}
}

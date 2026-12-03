void FontRealised::Realise(Surface &surface, int zoomLevel, Technology technology, const FontSpecification &specification, const char *localeName) {
	PLATFORM_ASSERT(specification.fontName);
	FontContext context{this, &surface, &specification, technology, localeName, {}};
	if (!notex_view_font_realise(&context, specification.size, zoomLevel, specification.checkMonospaced, FontCall)) {
		if (context.error) std::rethrow_exception(context.error);
		throw std::logic_error("font policy failure");
	}
}
bool MarginStyle::ShowsFolding() const noexcept { return notex_view_style_scalar(1, mask, 0) != 0; }
void ViewStyle::CalculateMarginWidthAndMask() noexcept { ViewContext context{this}; RunView(context, 0); }
void ViewStyle::Refresh(Surface &surface, int tabInChars) { ViewContext context{this, &surface, &fonts}; RunView(context, 1, tabInChars); }
int ViewStyle::AllocateExtendedStyles(int numberStyles) { const int start = nextExtendedStyle; nextExtendedStyle = static_cast<int>(notex_view_style_scalar(6, nextExtendedStyle, numberStyles)); EnsureStyle(nextExtendedStyle); return start; }
void ViewStyle::EnsureStyle(size_t index) { if (notex_view_style_scalar(4, static_cast<ptrdiff_t>(index), static_cast<ptrdiff_t>(styles.size()))) AllocStyles(static_cast<size_t>(notex_view_style_scalar(5, index, 0))); }
void ViewStyle::ClearStyles() { ViewContext context{this}; RunView(context, 2); }
int ViewStyle::ExternalMarginWidth() const noexcept { return static_cast<int>(notex_view_style_scalar(2, marginInside, fixedColumnWidth)); }
int ViewStyle::MarginFromLocation(Point point) const noexcept { ViewContext context{const_cast<ViewStyle *>(this)}; return static_cast<int>(RunView(context, 3, 0, 0, point.x).integer); }
bool ViewStyle::ValidStyle(size_t index) const noexcept { return notex_view_style_scalar(3, static_cast<ptrdiff_t>(index), static_cast<ptrdiff_t>(styles.size())) != 0; }
void ViewStyle::CalcLargestMarkerHeight() noexcept { ViewContext context{this}; RunView(context, 4); }
int ViewStyle::GetFrameWidth() const noexcept { ViewContext context{const_cast<ViewStyle *>(this)}; return static_cast<int>(RunView(context, 5).integer); }
bool ViewStyle::IsLineFrameOpaque(bool active, bool contains) const { ViewContext context{const_cast<ViewStyle *>(this)}; return RunView(context, 6, active, contains).integer != 0; }
ColourOptional ViewStyle::Background(int marks, bool active, bool contains) const { ViewContext context{const_cast<ViewStyle *>(this)}; const ptrdiff_t result = RunView(context, 7, marks, active | (static_cast<int>(contains) << 1)).integer; return result & (ptrdiff_t{1} << 32) ? ColourOptional(ColourRGBA(static_cast<int>(result))) : ColourOptional(); }
bool ViewStyle::SelectionBackgroundDrawn() const noexcept { ViewContext context{const_cast<ViewStyle *>(this)}; return RunView(context, 8).integer != 0; }
bool ViewStyle::SelectionTextDrawn() const { ViewContext context{const_cast<ViewStyle *>(this)}; return RunView(context, 9).integer != 0; }
bool ViewStyle::WhitespaceBackgroundDrawn() const { ViewContext context{const_cast<ViewStyle *>(this)}; return RunView(context, 10).integer != 0; }
bool ViewStyle::WhiteSpaceVisible(bool inIndent) const noexcept { ViewContext context{const_cast<ViewStyle *>(this)}; return RunView(context, 11, inIndent).integer != 0; }
ColourRGBA ViewStyle::WrapColour() const { ViewContext context{const_cast<ViewStyle *>(this)}; return ColourRGBA(static_cast<int>(RunView(context, 12).integer)); }
void ViewStyle::AddMultiEdge(int column, ColourRGBA colour) { ViewContext context{this}; RunView(context, 13, column, static_cast<uint32_t>(colour.AsInteger())); }
ColourOptional ViewStyle::ElementColour(Element element) const { ViewContext context{const_cast<ViewStyle *>(this)}; const ptrdiff_t result = RunView(context, 14, static_cast<int>(element)).integer; return result & (ptrdiff_t{1} << 32) ? ColourOptional(ColourRGBA(static_cast<int>(result))) : ColourOptional(); }
ColourRGBA ViewStyle::ElementColourForced(Element element) const { ViewContext context{const_cast<ViewStyle *>(this)}; return ColourRGBA(static_cast<int>(RunView(context, 15, static_cast<int>(element)).integer)); }
bool ViewStyle::ResetElement(Element element) { ViewContext context{this}; return RunView(context, 16, static_cast<int>(element)).integer != 0; }
bool ViewStyle::SetElementColour(Element element, ColourRGBA colour) { ViewContext context{this}; return RunView(context, 17, static_cast<int>(element), static_cast<uint32_t>(colour.AsInteger())).integer != 0; }
bool ViewStyle::SetElementColourOptional(Element element, uptr_t enabled, sptr_t rgb) { if (notex_view_style_scalar(8, static_cast<ptrdiff_t>(enabled), 0)) return SetElementColour(element, ColourRGBA(static_cast<int>(notex_view_style_scalar(7, rgb, 0)))); return ResetElement(element); }
void ViewStyle::SetElementRGB(Element element, int rgb) { ViewContext context{this}; RunView(context, 19, static_cast<int>(element), rgb); }
void ViewStyle::SetElementAlpha(Element element, int alpha) { ViewContext context{this}; RunView(context, 20, static_cast<int>(element), alpha); }
bool ViewStyle::ElementIsSet(Element element) const { ViewContext context{const_cast<ViewStyle *>(this)}; return RunView(context, 21, static_cast<int>(element)).integer != 0; }
bool ViewStyle::ElementAllowsTranslucent(Element element) const { ViewContext context{const_cast<ViewStyle *>(this)}; return RunView(context, 28, static_cast<int>(element)).integer != 0; }
bool ViewStyle::SetElementBase(Element element, ColourRGBA colour) { ViewContext context{this}; return RunView(context, 22, static_cast<int>(element), static_cast<uint32_t>(colour.AsInteger())).integer != 0; }
bool ViewStyle::SetWrapState(Wrap value) noexcept { const bool changed = notex_view_style_scalar(0, static_cast<int>(wrap.state), static_cast<int>(value)) != 0; wrap.state = value; return changed; }
bool ViewStyle::SetWrapVisualFlags(WrapVisualFlag value) noexcept { const bool changed = notex_view_style_scalar(0, static_cast<int>(wrap.visualFlags), static_cast<int>(value)) != 0; wrap.visualFlags = value; return changed; }
bool ViewStyle::SetWrapVisualFlagsLocation(WrapVisualLocation value) noexcept { const bool changed = notex_view_style_scalar(0, static_cast<int>(wrap.visualFlagsLocation), static_cast<int>(value)) != 0; wrap.visualFlagsLocation = value; return changed; }
bool ViewStyle::SetWrapVisualStartIndent(int value) noexcept { const bool changed = notex_view_style_scalar(0, wrap.visualStartIndent, value) != 0; wrap.visualStartIndent = value; return changed; }
bool ViewStyle::SetWrapIndentMode(WrapIndentMode value) noexcept { const bool changed = notex_view_style_scalar(0, static_cast<int>(wrap.indentMode), static_cast<int>(value)) != 0; wrap.indentMode = value; return changed; }
void ViewStyle::AllocStyles(size_t size) { ViewContext context{this}; RunView(context, 23, static_cast<ptrdiff_t>(size)); }
void ViewStyle::CreateAndAddFont(const FontSpecification &specification) { ViewContext context{this, nullptr, &fonts}; CreateViewFont(context, specification); }
FontRealised *ViewStyle::Find(const FontSpecification &specification) { ViewContext context{this, nullptr, &fonts}; return FindViewFont(context, specification); }
void ViewStyle::FindMaxAscentDescent() noexcept { ViewContext context{this}; RunView(context, 25); }

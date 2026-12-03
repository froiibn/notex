namespace {
using NotexDocumentBraceProbe = ptrdiff_t (*)(const void *, unsigned int, ptrdiff_t, int) noexcept;
extern "C" ptrdiff_t notex_document_brace_match(const void *, NotexDocumentBraceProbe, ptrdiff_t, ptrdiff_t, bool, int) noexcept;
extern "C" ptrdiff_t notex_document_extend_style(const void *, NotexDocumentBraceProbe, ptrdiff_t, int, bool) noexcept;
}
Sci::Position Document::BraceMatch(Sci::Position position, Sci::Position, Sci::Position start, bool useStart) noexcept {
	const auto read = +[](const void *opaque, unsigned int op, ptrdiff_t position, int direction) noexcept -> ptrdiff_t {
		const auto &document = *static_cast<const Document *>(opaque);
		switch (op) {
		case 0: return static_cast<unsigned char>(document.CharAt(position));
		case 1: return document.StyleIndexAt(position);
		case 2: return document.GetEndStyled();
		case 3: return document.LengthNoExcept();
		case 4: return document.DBCSMinTrailByte();
		case 5: return document.MovePositionOutsideChar(position, direction, false);
		default: return 0;
		}
	};
	return notex_document_brace_match(this, read, position, start, useStart, dbcsCodePage);
}
Sci::Position Document::ExtendStyleRange(Sci::Position position, int delta, bool singleLine) noexcept {
	const auto read = +[](const void *opaque, unsigned int op, ptrdiff_t position, int) noexcept -> ptrdiff_t {
		const auto &document = *static_cast<const Document *>(opaque);
		switch (op) {
		case 0: return static_cast<unsigned char>(document.cb.CharAt(position));
		case 3: return document.LengthNoExcept();
		case 6: return static_cast<unsigned char>(document.cb.StyleAt(position));
		default: return 0;
		}
	};
	return notex_document_extend_style(this, read, position, delta, singleLine);
}

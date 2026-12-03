struct Document {
	BraceInput input;
	mutable std::array<BraceEvent, 1024> trace{};
	mutable size_t used = 0;
	struct Cells {
		Document &document;
		char CharAt(Sci::Position position) const noexcept { return document.CharAt(position); }
		char StyleAt(Sci::Position position) const noexcept {
			document.Record(6, position);
			return position >= 0 && position < document.input.length ? static_cast<char>(document.input.styles[position]) : 0;
		}
	} cb;
	int dbcsCodePage;
	explicit Document(const BraceInput &value) : input(value), cb{*this}, dbcsCodePage(value.page) {}
	void Record(unsigned int op, Sci::Position position = 0, int direction = 0) const noexcept { trace[used++] = {op, position, direction}; }
	char CharAt(Sci::Position position) const noexcept {
		Record(0, position);
		return position >= 0 && position < input.length ? static_cast<char>(input.bytes[position]) : 0;
	}
	int StyleIndexAt(Sci::Position position) const noexcept {
		Record(1, position);
		return position >= 0 && position < input.length ? input.styles[position] : 0;
	}
	Sci::Position GetEndStyled() const noexcept { Record(2); return input.styled; }
	Sci::Position LengthNoExcept() const noexcept { Record(3); return input.length; }
	unsigned char DBCSMinTrailByte() const noexcept { Record(4); return input.minimum; }
	Sci::Position MovePositionOutsideChar(Sci::Position position, int direction, bool) const noexcept {
		Record(5, position, direction);
		return position >= 0 && position < input.length && input.trail[position] ? position + direction : position;
	}
	Sci::Position ExtendStyleRange(Sci::Position, int, bool) noexcept;
	Sci::Position BraceMatch(Sci::Position, Sci::Position, Sci::Position, bool) noexcept;
};

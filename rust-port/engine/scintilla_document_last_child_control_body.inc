// Each native operation executes after Rust returns. Exceptions therefore
// unwind the original native frame without exception_ptr capture or copies.
NotexLastChildControlFrame frame{};
for (;;) {
	switch (notex_document_last_child_control(&frame, parent, lastLine)) {
	case 0: return frame.output;
	case 1: frame.output = level.has_value(); break;
	case 2: frame.output = static_cast<int>(*level); break;
	case 3: frame.output = static_cast<int>(GetFoldLevel(frame.input)); break;
	case 4: frame.output = LinesTotal(); break;
	case 5: frame.output = LineStart(frame.input); break;
	case 6: frame.output = GetEndStyled(); break;
	case 7: EnsureStyledTo(frame.input); break;
	}
}

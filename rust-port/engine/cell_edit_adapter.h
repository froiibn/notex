// Native state, storage calls and exception transport. Sequencing lives in Rust.
using NotexCellEditCall = bool (*)(void *,int,Sci::Position,Sci::Position,Sci::Position *) noexcept;
extern "C" int notex_cell_buffer_edit(void *,NotexCellEditCall,int,int,Sci::Position) noexcept;
struct NotexCellEditContext {
	CellBuffer &cells;
	Action step;
	Sci::Position position;
	Sci::Position length;
	const char *input;
	const char *data;
	bool *startSequence;
	std::exception_ptr failure;
};

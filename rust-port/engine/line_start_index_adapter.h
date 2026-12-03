// Native storage, casts and exception boundary only. Policies run in Rust.
using NotexLineIndexCall = bool (*)(void *, int, Sci::Position, Sci::Position, Sci::Position *) noexcept;
extern "C" {
bool notex_cell_index_allocate(void *, NotexLineIndexCall, int *, Sci::Line, bool) noexcept;
bool notex_cell_index_release(void *, NotexLineIndexCall, int *) noexcept;
bool notex_cell_index_active(int) noexcept;
Sci::Position notex_cell_index_width(void *, NotexLineIndexCall, Sci::Line, bool) noexcept;
void notex_cell_index_set_width(void *, NotexLineIndexCall, Sci::Line, Sci::Position, bool) noexcept;
void notex_cell_index_reserve(void *, NotexLineIndexCall, Sci::Line) noexcept;
void notex_cell_index_insert(void *, NotexLineIndexCall, Sci::Line, Sci::Line, bool) noexcept;
}

template <typename POS>
class LineStartIndex {
	struct Context {
		LineStartIndex *owner;
		std::exception_ptr failure;
		void Check() const {if (failure) std::rethrow_exception(failure);}
	};
	static bool Native(void *opaque, int operation, Sci::Position a, Sci::Position b, Sci::Position *result) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		if (context.failure) return false;
		try {
			auto &starts = context.owner->starts;
			switch (operation) {
			case 0: *result = starts.Partitions(); break;
			case 1: *result = starts.PositionFromPartition(static_cast<POS>(a)); break;
			case 2: starts.InsertPartition(static_cast<POS>(a), static_cast<POS>(b)); break;
			case 3: starts.DeleteAll(); break;
			case 4: starts.ReAllocate(a); break;
			case 5: starts.InsertText(static_cast<POS>(a), static_cast<POS>(b)); break;
			}
			return true;
		} catch (...) {context.failure = std::current_exception(); return false;}
	}
public:
	int refCount = 0;
	Partitioning<POS> starts{4};
	bool Allocate(Sci::Line lines) {
		Context context{this,{}};
		const bool changed = notex_cell_index_allocate(&context, Native, &refCount, lines, sizeof(POS) == 8);
		context.Check(); return changed;
	}
	bool Release() {
		Context context{this,{}};
		const bool changed = notex_cell_index_release(&context, Native, &refCount);
		context.Check(); return changed;
	}
	[[nodiscard]] bool Active() const noexcept {return notex_cell_index_active(refCount);}
	[[nodiscard]] Sci::Position LineWidth(Sci::Line line) const noexcept {
		Context context{const_cast<LineStartIndex *>(this),{}};
		return notex_cell_index_width(&context, Native, line, sizeof(POS) == 8);
	}
	void SetLineWidth(Sci::Line line, Sci::Position width) noexcept {
		Context context{this,{}};
		notex_cell_index_set_width(&context, Native, line, width, sizeof(POS) == 8);
	}
	void AllocateLines(Sci::Line lines) {
		Context context{this,{}};
		notex_cell_index_reserve(&context, Native, lines); context.Check();
	}
	void InsertLines(Sci::Line line, Sci::Line lines) {
		Context context{this,{}};
		notex_cell_index_insert(&context, Native, line, lines, sizeof(POS) == 8); context.Check();
	}
};

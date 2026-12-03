// Native generic-value ownership only; index/merge policy is implemented in Rust.
extern "C" {
using NotexSparsePosition = ptrdiff_t (*)(const void *, size_t) noexcept;
using NotexSparseEqual = bool (*)(const void *, size_t) noexcept;
size_t notex_sparse_find(const void *, size_t, ptrdiff_t, NotexSparsePosition) noexcept;
bool notex_sparse_lookup_needed(size_t, ptrdiff_t, ptrdiff_t) noexcept;
size_t notex_sparse_value_index(size_t, size_t, ptrdiff_t, ptrdiff_t) noexcept;
bool notex_sparse_append(size_t, bool) noexcept;
bool notex_sparse_after(ptrdiff_t, ptrdiff_t *) noexcept;
bool notex_sparse_different(const void *, size_t, size_t, size_t, NotexSparseEqual) noexcept;
size_t notex_sparse_append_start(size_t, size_t, bool) noexcept;
bool notex_sparse_changed(bool, bool) noexcept;
}

template <typename T>
class SparseState {
	struct State {
		Sci_Position position;
		T value;
		constexpr State(Sci_Position position_, T value_) noexcept : position(position_), value(std::move(value_)) {}
		bool operator==(const State &other) const noexcept { return position == other.position && value == other.value; }
	};
	Sci_Position positionFirst;
	using stateVector = std::vector<State>;
	stateVector states;
	static ptrdiff_t Position(const void *context, size_t index) noexcept {
		return static_cast<const SparseState *>(context)->states[index].position;
	}
	typename stateVector::iterator Find(Sci_Position position) {
		const State searchValue(position, T());
		return states.begin() + notex_sparse_find(this, states.size(), searchValue.position, Position);
	}
	struct Comparison {
		const SparseState *left;
		const SparseState *right;
		size_t low;
		std::exception_ptr error;
	};
	static bool Equal(const void *context, size_t index) noexcept {
		auto &comparison = *const_cast<Comparison *>(static_cast<const Comparison *>(context));
		try { return comparison.left->states[comparison.low + index] == comparison.right->states[index]; }
		catch (...) { comparison.error = std::current_exception(); return false; }
	}
public:
	explicit SparseState(Sci_Position positionFirst_=-1) : positionFirst(positionFirst_) {}
	void Set(Sci_Position position, T value) {
		Delete(position);
		const bool differs = states.empty() ? false : value != states.back().value;
		if (notex_sparse_append(states.size(), differs)) states.emplace_back(position, value);
	}
	T ValueAt(Sci_Position position) {
		if (!notex_sparse_lookup_needed(states.size(), position, states.empty() ? 0 : states.front().position)) return T();
		const auto low = Find(position);
		return states[notex_sparse_value_index(low - states.begin(), states.size(), position,
			low == states.end() ? 0 : low->position)].value;
	}
	bool Delete(Sci_Position position) {
		const auto low = Find(position);
		if (low != states.end()) { states.erase(low, states.end()); return true; }
		return false;
	}
	[[nodiscard]] T StartAt(Sci_Position position) { Delete(position); return ValueAt(position); }
	[[nodiscard]] size_t size() const { return states.size(); }
	bool Merge(const SparseState<T> &other, Sci_Position ignoreAfter) {
		ptrdiff_t after = 0;
		if (notex_sparse_after(ignoreAfter, &after)) Delete(after);
		const auto low = Find(other.positionFirst);
		Comparison comparison{this, &other, static_cast<size_t>(low - states.begin()), {}};
		const bool different = notex_sparse_different(&comparison, states.size(), comparison.low, other.states.size(), Equal);
		if (comparison.error) std::rethrow_exception(comparison.error);
		if (!different) return false;
		const bool erased = low != states.end();
		if (erased) states.erase(low, states.end());
		const bool same = !states.empty() && !other.states.empty() ? states.back().value == other.states.front().value : false;
		const size_t start = notex_sparse_append_start(states.size(), other.states.size(), same);
		const bool appended = start != other.states.size();
		if (appended) states.insert(states.end(), other.states.begin() + start, other.states.end());
		return notex_sparse_changed(erased, appended);
	}
};

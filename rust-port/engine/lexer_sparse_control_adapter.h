// C++ owns typed values, vector storage and exception unwinding. Rust chooses
// each operation; returning between operations preserves native T lifetimes.
extern "C" {
using NotexSparsePosition = ptrdiff_t (*)(const void *, size_t) noexcept;
size_t notex_sparse_find(const void *, size_t, ptrdiff_t, NotexSparsePosition) noexcept;
}

template <typename T>
class SparseState {
	struct State {
		Sci_Position position;
		T value;
		constexpr State(Sci_Position position_, T value_) noexcept : position(position_), value(std::move(value_)) {}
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
	// The original State equality operator is noexcept, including T equality.
	static bool StateValueEqual(const T &left, const T &right) noexcept { return left == right; }
	NotexSparseControlFrame Run(unsigned kind, Sci_Position position, const SparseState &other, const T *value = nullptr) {
		NotexSparseControlFrame frame{};
		for (;;) {
			switch (notex_sparse_control(&frame, kind, states.size(), other.states.size(), position, other.positionFirst)) {
			case 0: case 7: case 8: case 15: return frame;
			case 1: frame.index = Find(frame.position) - states.begin(); break;
			case 2: states.erase(states.begin() + frame.index, states.end()); break;
			case 3: frame.flag = *value != states.back().value; break;
			case 4: states.emplace_back(position, *value); break;
			case 5: frame.position = states.front().position; break;
			case 6: frame.position = states[frame.index].position; break;
			case 9: frame.flag = Delete(frame.position); break;
			case 11:
				frame.position = states[frame.index].position;
				frame.otherPosition = other.states[frame.cursor].position;
				break;
			case 12: frame.flag = StateValueEqual(states[frame.index].value, other.states[frame.cursor].value); break;
			case 13: frame.flag = states.back().value == other.states.front().value; break;
			case 14: states.insert(states.end(), other.states.begin() + frame.index, other.states.end()); break;
			}
		}
	}
public:
	explicit SparseState(Sci_Position positionFirst_ = -1) : positionFirst(positionFirst_) {}
	void Set(Sci_Position position, T value) { Run(0, position, *this, &value); }
	T ValueAt(Sci_Position position) {
		const auto frame = Run(1, position, *this);
		switch (frame.stage) {
		case 100: return T();
		default: return states[frame.index].value;
		}
	}
	bool Delete(Sci_Position position) { return Run(2, position, *this).flag; }
	[[nodiscard]] T StartAt(Sci_Position position) { Run(4, position, *this); return ValueAt(position); }
	[[nodiscard]] size_t size() const { return states.size(); }
	bool Merge(const SparseState &other, Sci_Position ignoreAfter) { return Run(3, ignoreAfter, other).flag; }
};

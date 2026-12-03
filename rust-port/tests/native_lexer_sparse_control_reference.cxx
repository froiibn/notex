#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdio>
#include <cstdlib>
#include <exception>
#include <new>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>
#include "Scintilla.h"
#include "SparseState.h"
#undef SPARSESTATE_H
#define Lexilla NotexSparseControlOriginal
#include "../../lexilla/lexlib/SparseState.h"
#undef Lexilla

#ifdef NOTEX_SPARSE_CONTROL_ALLOCATION_TEST
static int allocationFailure = -1;
void *operator new(size_t size) {
	if (allocationFailure == 0) { allocationFailure = -1; throw std::bad_alloc(); }
	if (allocationFailure > 0) --allocationFailure;
	if (void *memory = std::malloc(size ? size : 1)) return memory;
	throw std::bad_alloc();
}
void operator delete(void *memory) noexcept { std::free(memory); }
void operator delete(void *memory, size_t) noexcept { std::free(memory); }
#endif

namespace {
struct Event {
	int kind, value;
	size_t size;
	bool operator==(const Event &other) const { return kind == other.kind && value == other.value && size == other.size; }
};
std::vector<Event> events;
const void *observed = nullptr;
size_t (*observe)(const void *) = nullptr;
int failKind = 0, failAfter = -1;
void Record(int kind, int value) {
	events.push_back({kind, value, observed ? observe(observed) : 0});
	if (kind == failKind && failAfter-- == 0) throw std::runtime_error("typed operation");
}
struct Value {
	int value = 0;
	Value() { Record(1, value); }
	explicit Value(int value_) : value(value_) { Record(2, value); }
	Value(const Value &other) : value(other.value) { Record(3, value); }
	Value(Value &&other) noexcept : value(other.value) { Record(4, value); }
	~Value() { Record(5, value); }
	Value &operator=(const Value &other) { value = other.value; Record(8, value); return *this; }
	bool operator!=(const Value &other) const { Record(6, value); return value != other.value; }
	bool operator==(const Value &other) const { Record(7, value); return value == other.value; }
};
template <template <typename> class Sparse>
std::vector<Event> Session(int operation, int fail, int after) {
	failKind = 0;
	observed = nullptr;
	events.clear();
	Sparse<Value> state;
	Sparse<Value> other(10);
	state.Set(0, Value(1)); state.Set(10, Value(2)); state.Set(20, Value(3));
	other.Set(10, Value(2)); other.Set(20, Value(3));
	if (operation == 4) { other.Set(10, Value(1)); other.Set(15, Value(4)); other.Set(20, Value(5)); }
	if (operation == 6) other.Delete(-1);
	events.clear();
	observed = &state;
	observe = [](const void *context) { return static_cast<const Sparse<Value> *>(context)->size(); };
	failKind = fail; failAfter = after;
	try {
		switch (operation) {
		case 0: state.Set(5, Value(9)); break;
		case 1: { const auto value = state.ValueAt(7); break; }
		case 2: Record(9, state.Delete(5)); break;
		case 3: { const auto value = state.StartAt(5); break; }
		case 4: case 5: case 6: Record(9, state.Merge(other, 100)); break;
		case 7: { const auto value = state.ValueAt(-1); break; }
		case 8: { const auto value = state.ValueAt(100); break; }
		case 9: Record(9, state.Merge(other, 15)); break;
		}
	} catch (const std::runtime_error &) { failKind = 0; Record(10, operation); }
	failKind = 0;
	for (int position : {-1, 0, 5, 10, 15, 20, 100}) { const auto value = state.ValueAt(position); Record(11, value.value); }
	Record(12, static_cast<int>(state.size()));
	observed = nullptr;
	return events;
}
#ifdef NOTEX_SPARSE_CONTROL_ALLOCATION_TEST
struct AllocationResult {
	bool threw;
	size_t size;
	std::vector<std::string> values;
	bool operator==(const AllocationResult &other) const { return threw == other.threw && size == other.size && values == other.values; }
};
template <template <typename> class Sparse>
AllocationResult AllocationSession(int operation, int failure) {
	Sparse<std::string> state, other(10);
	const std::string payload(3000, 'x');
	state.Set(0, "first"); state.Set(10, "second"); state.Set(20, "third");
	other.Set(10, payload); other.Set(15, "changed"); other.Set(20, "last");
	AllocationResult result{};
	allocationFailure = failure;
	try {
		switch (operation) {
		case 0: state.Set(5, payload); break;
		case 1: state.Set(30, payload); break;
		case 2: state.Merge(other, 100); break;
		case 3: { const auto value = other.ValueAt(12); break; }
		case 4: { auto copy = state; copy.Set(7, payload); break; }
		}
	} catch (const std::bad_alloc &) { result.threw = true; }
	allocationFailure = -1;
	result.size = state.size();
	for (int position : {-1, 0, 5, 10, 15, 20, 100}) result.values.push_back(state.ValueAt(position));
	return result;
}
#endif
}

extern "C" int notex_compare_lexer_sparse_control_reference() {
	static_assert(sizeof(Lexilla::SparseState<Value>) == sizeof(NotexSparseControlOriginal::SparseState<Value>));
	static_assert(alignof(Lexilla::SparseState<Value>) == alignof(NotexSparseControlOriginal::SparseState<Value>));
	size_t cases = 0;
	for (int operation = 0; operation < 10; ++operation) {
		for (int kind : {0, 1, 3, 6, 7}) {
			// State equality is noexcept in upstream. Throw only at Merge's
			// separate boundary comparison, where upstream permits unwinding.
			if (kind == 7 && operation != 4) continue;
			for (int after = 0; after < 10; ++after) {
				const auto port = Session<Lexilla::SparseState>(operation, kind, after);
				const auto original = Session<NotexSparseControlOriginal::SparseState>(operation, kind, after);
				if (port != original) {
					std::fprintf(stderr, "Sparse continuation mismatch: op=%d kind=%d after=%d (%zu/%zu)\n", operation, kind, after, port.size(), original.size());
					return 1;
				}
				++cases;
			}
		}
	}
	std::printf("SparseState exact original-header typed lifecycle/exception/reentry sessions passed: %zu\n", cases);
#ifdef NOTEX_SPARSE_CONTROL_ALLOCATION_TEST
	for (int operation = 0; operation < 5; ++operation) for (int failure = 0; failure < 16; ++failure) {
		const auto port = AllocationSession<Lexilla::SparseState>(operation, failure);
		const auto original = AllocationSession<NotexSparseControlOriginal::SparseState>(operation, failure);
		if (!(port == original)) return 3;
	}
	std::puts("SparseState original-header allocation failure sessions passed: 80");
#endif
	return 0;
}
#ifdef NOTEX_SPARSE_CONTROL_STANDALONE
extern "C" bool notex_compare_lexer_shared_reference();
int main() {
	if (!notex_compare_lexer_shared_reference()) return 2;
	return notex_compare_lexer_sparse_control_reference();
}
#endif

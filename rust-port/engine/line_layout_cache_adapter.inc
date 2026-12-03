namespace {
using NotexLayoutCacheCallback = bool (*)(void *, unsigned int, ptrdiff_t, ptrdiff_t, ptrdiff_t *) noexcept;
extern "C" ptrdiff_t notex_line_layout_cache(void *, NotexLayoutCacheCallback, unsigned int, const ptrdiff_t *) noexcept;
template<class Function>
ptrdiff_t RunNotexLayoutCache(Function &function, unsigned int kind, const ptrdiff_t *args) {
	struct Context { Function &function; std::exception_ptr error; } context{function, {}};
	const auto callback = +[](void *opaque, unsigned int operation, ptrdiff_t first, ptrdiff_t second, ptrdiff_t *result) noexcept {
		auto &context = *static_cast<Context *>(opaque);
		try { *result = context.function(operation, first, second); return true; }
		catch (...) { context.error = std::current_exception(); return false; }
	};
	const auto result = notex_line_layout_cache(&context, callback, kind, args);
	if (context.error) std::rethrow_exception(context.error);
	return result;
}
}

size_t LineLayoutCache::EntryForLine(Sci::Line line) const noexcept {
	const ptrdiff_t args[]{line};
	auto native = [&](unsigned int op, ptrdiff_t, ptrdiff_t) -> ptrdiff_t {
		switch(op) { case 0: return static_cast<int>(level); case 1: return cache.size(); }
		return 0;
	};
	return static_cast<size_t>(RunNotexLayoutCache(native, 0, args));
}
void LineLayoutCache::AllocateForLevel(Sci::Line screen, Sci::Line document) {
	const ptrdiff_t args[]{screen, document};
	auto native = [&](unsigned int op, ptrdiff_t first, ptrdiff_t second) -> ptrdiff_t {
		switch(op) {
		case 0: return static_cast<int>(level);
		case 1: return cache.size();
		case 3: maxValidity = static_cast<LineLayout::ValidLevel>(first); break;
		case 4: cache.resize(first); break;
		case 5: return !!cache[first];
		case 6: return cache[first]->LineNumber();
		case 7: cache[first].reset(); break;
		case 8: std::swap(cache[first], cache[second]); break;
		case 9: cache[first] = std::move(cache[second]); break;
		}
		return 0;
	};
	RunNotexLayoutCache(native, 1, args);
}
void LineLayoutCache::Deallocate() noexcept {
	auto native = [&](unsigned int op, ptrdiff_t first, ptrdiff_t) -> ptrdiff_t {
		switch(op) { case 3: maxValidity = static_cast<LineLayout::ValidLevel>(first); break; case 11: cache.clear(); break; }
		return 0;
	};
	RunNotexLayoutCache(native, 2, nullptr);
}
void LineLayoutCache::Invalidate(LineLayout::ValidLevel validity) noexcept {
	const ptrdiff_t args[]{static_cast<int>(validity)};
	auto native = [&](unsigned int op, ptrdiff_t first, ptrdiff_t second) -> ptrdiff_t {
		switch(op) {
		case 1: return cache.size();
		case 2: return static_cast<int>(maxValidity);
		case 3: maxValidity = static_cast<LineLayout::ValidLevel>(first); break;
		case 5: return !!cache[first];
		case 10: cache[first]->Invalidate(static_cast<LineLayout::ValidLevel>(second)); break;
		}
		return 0;
	};
	RunNotexLayoutCache(native, 3, args);
}
void LineLayoutCache::SetLevel(LineCache levelNew) noexcept {
	const ptrdiff_t args[]{static_cast<int>(levelNew)};
	auto native = [&](unsigned int op, ptrdiff_t first, ptrdiff_t) -> ptrdiff_t {
		switch(op) {
		case 0: return static_cast<int>(level);
		case 3: maxValidity = static_cast<LineLayout::ValidLevel>(first); break;
		case 11: cache.clear(); break;
		case 12: level = static_cast<LineCache>(first); break;
		}
		return 0;
	};
	RunNotexLayoutCache(native, 4, args);
}
std::shared_ptr<LineLayout> LineLayoutCache::Retrieve(Sci::Line line, Sci::Line caret, int maxChars, int clock, Sci::Line screen, Sci::Line document) {
	const ptrdiff_t args[]{line, caret, maxChars, clock, screen, document};
	std::shared_ptr<LineLayout> result;
	auto native = [&](unsigned int op, ptrdiff_t first, ptrdiff_t second) -> ptrdiff_t {
		switch(op) {
		case 0: return static_cast<int>(level);
		case 1: return cache.size();
		case 2: return static_cast<int>(maxValidity);
		case 3: maxValidity = static_cast<LineLayout::ValidLevel>(first); break;
		case 4: cache.resize(first); break;
		case 5: return !!cache[first];
		case 6: return cache[first]->LineNumber();
		case 7: cache[first].reset(); break;
		case 8: std::swap(cache[first], cache[second]); break;
		case 9: cache[first] = std::move(cache[second]); break;
		case 10: cache[first]->Invalidate(static_cast<LineLayout::ValidLevel>(second)); break;
		case 13: return styleClock;
		case 14: styleClock = static_cast<int>(first); break;
		case 15: return cache[first]->CanHold(line, maxChars);
		case 16: cache[first] = std::make_shared<LineLayout>(line, maxChars); break;
		case 17: result = cache[first]; break;
		case 18: result = std::make_shared<LineLayout>(line, maxChars); break;
		}
		return 0;
	};
	RunNotexLayoutCache(native, 5, args);
	return result;
}

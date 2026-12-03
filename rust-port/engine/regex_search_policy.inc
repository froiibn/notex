// Document calls, Boost execution and exception ownership stay native. Search
// range traversal and empty/backward result selection run in Rust.
template <class CharT, class CharacterIterator>
BoostRegexSearch::Match BoostRegexSearch::EncodingDependent<CharT, CharacterIterator>::FindTextPolicy(SearchParameters &search, bool backward)
{
	struct Context {
		EncodingDependent *owner;
		SearchParameters *search;
		std::exception_ptr error;
		MatchResults best;
	} context{this, &search, {}, MatchResults()};
	const auto query = +[](void *opaque, unsigned int operation, ptrdiff_t first, ptrdiff_t last, NotexRegexRange *range) noexcept -> int {
		auto &state = *static_cast<Context *>(opaque);
		try {
			switch (operation) {
			case 0: {
				CharacterIterator end(state.search->_document, last, last);
				CharacterIterator base(state.search->_document, 0, last);
				const bool found = boost::regex_search(CharacterIterator(state.search->_document, first, last), end,
					state.owner->_match, state.owner->_regex, state.search->_boostRegexFlags, base);
				if (found) {
					range->start = state.owner->_match[0].first.pos();
					range->end = state.owner->_match[0].second.pos();
				}
				return found ? 1 : 0;
			}
			case 1: range->start = static_cast<unsigned char>(state.search->_document->CharAt(first)); return 1;
			case 2: range->start = state.search->_document->NextPosition(first, 1); return 1;
			case 3: state.best = state.owner->_match; return 1;
			default: return -1;
			}
		} catch (...) { state.error = std::current_exception(); return -1; }
	};
	NotexRegexRange range{};
	const bool allowedAtStart = search._is_allowed_empty_at_start_position;
	if (backward) {
		search._direction = 1;
		search._is_allowed_empty_at_start_position = search._is_allowed_empty;
	}
	const int found = notex_regex_select(search._startPosition, search._endPosition, backward,
		search._is_allowed_empty, allowedAtStart, search._skip_windows_line_end_as_one_character, &context, query, &range);
	if (context.error) std::rethrow_exception(context.error);
	if (found > 0) return Match(search._document, range.start, range.end);
	return Match();
}

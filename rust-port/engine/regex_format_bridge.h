#ifndef NOTEX_REGEX_FORMAT_BRIDGE_H
#define NOTEX_REGEX_FORMAT_BRIDGE_H
#include <cctype>
#include <cwctype>
#include <exception>
#include <stdexcept>
#include <string>
#include <type_traits>
#include <vector>
#include "regex_format_ffi.h"

// Capture lookup and iterator reads are native data access, with exceptions
// contained here. Replacement-language evaluation and output storage use Rust.
template<class Char, class Results>
std::basic_string<Char> NotexRegexFormat(const Results &results, const Char *text)
{
	// match_results::format validates even an empty/literal replacement first.
	(void)results.prefix();
	struct Context { const Results *results; std::vector<uint16_t> capture; std::exception_ptr error; } context{&results, {}, {}};
	const auto query = +[](void *opaque, unsigned int operation, int index, const uint16_t *name, size_t length, NotexRegexCapture *out) noexcept -> bool {
		auto &state = *static_cast<Context *>(opaque);
		try {
			if (operation == 3) { out->number = static_cast<int>(state.results->size()); return true; }
			if (operation == 5) {
				const bool upper = (index & 1) != 0;
				if constexpr (sizeof(Char) == 1) out->number = upper ? std::toupper(static_cast<unsigned char>(index >> 1)) : std::tolower(static_cast<unsigned char>(index >> 1));
				else out->number = upper ? std::towupper(static_cast<wchar_t>(index >> 1)) : std::towlower(static_cast<wchar_t>(index >> 1));
				return true;
			}
			std::basic_string<Char> nativeName;
			for (size_t i = 0; i < length; ++i) nativeName.push_back(static_cast<Char>(name[i]));
			if (operation == 2) { out->number = state.results->named_subexpression_index(nativeName.data(), nativeName.data() + length); return true; }
			const auto &sub = operation == 1 ? state.results->named_subexpression(nativeName.data(), nativeName.data() + length) :
				(index == -1 ? state.results->prefix() : (index == -2 ? state.results->suffix() : (index == -3 ? state.results->get_last_closed_paren() : (*state.results)[index])));
			state.capture.clear();
			for (auto i = sub.first; i != sub.second; ++i) {
				if constexpr (sizeof(Char) == 1) state.capture.push_back(static_cast<unsigned char>(*i));
				else state.capture.push_back(static_cast<uint16_t>(*i));
			}
			out->data = state.capture.data(); out->length = state.capture.size(); out->matched = sub.matched;
			return true;
		} catch (...) { state.error = std::current_exception(); return false; }
	};
	std::vector<uint16_t> input;
	for (const Char *at = text; *at; ++at) {
		if constexpr (sizeof(Char) == 1) input.push_back(static_cast<unsigned char>(*at));
		else input.push_back(static_cast<uint16_t>(*at));
	}
	NotexRegexCapture output{};
	struct Owner { void *value; ~Owner() { notex_regex_format_drop(value); } } owner{
		notex_regex_format(input.data(), input.size(), sizeof(Char) != 1, &context, query, &output)};
	if (context.error) std::rethrow_exception(context.error);
	if (!owner.value) throw std::runtime_error("Rust replacement formatting failed");
	std::basic_string<Char> formatted;
	formatted.reserve(output.length);
	for (size_t i = 0; i < output.length; ++i) formatted.push_back(static_cast<Char>(output.data[i]));
	return formatted;
}
#endif

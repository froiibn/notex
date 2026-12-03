// Compare equal-edge trimming for the original and Rust selection case edits.
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <string>
#include <string_view>
#include <utility>

namespace NotexCaseEditReference {

#include "notex_editor_case_edit_bridge.inc"

struct Edit {
	size_t start;
	std::string_view text;
	std::string_view mapped;
};

Edit Original(std::string_view text, std::string_view mapped) {
#include "notex_reference_editor_case_edit.inc"
	return {firstDifference, text, mapped};
}

Edit Migrated(std::string_view text, std::string_view mapped) {
#include "notex_editor_case_edit_trim.inc"
	return {firstDifference, text, mapped};
}

bool Compare(std::string_view original, std::string_view mapped) {
	const auto expected = Original(original, mapped);
	const auto actual = Migrated(original, mapped);
	return expected.start == actual.start && expected.text == actual.text && expected.mapped == actual.mapped;
}

bool CompareAll() {
	if (!Compare(std::string(4197, 'x') + "\xc3\x9f" + std::string(4153, 'z'),
		std::string(4197, 'x') + "SS" + std::string(4153, 'z')))
		return false;
	if (!Compare("word\xe2\x84\xaa", "wordk"))
		return false;

	uint32_t random = 0xab8d4635;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	for (size_t sample = 0; sample < 512; ++sample) {
		std::string original;
		for (size_t i = 0; i < sample % 69; ++i)
			original += i % 9 ? static_cast<char>(next()) : '\0';
		for (size_t query = 0; query < 64; ++query) {
			const size_t start = next() % (original.size() + 1);
			const size_t width = next() % (original.size() - start + 1);
			const size_t inserted = next() % 15;
			std::string replacement;
			for (size_t i = 0; i < inserted; ++i)
				replacement += static_cast<char>(next());
			auto mapped = original;
			mapped.replace(start, width, replacement);
			if (!Compare(original, mapped)) {
				std::fprintf(stderr, "Case edit trim differs sample=%zu query=%zu\n", sample, query);
				return false;
			}
		}
	}
	return true;
}

}

extern "C" bool notex_compare_editor_case_edit_reference() {
	return NotexCaseEditReference::CompareAll();
}

// Oracle for RustRegexSearch (rust-port/src/sci/document/regex.rs): the original
// Document.cxx with two regular expression engines behind RegexSearchBase.
// - The product's bridge, engine/rust_regex_search.cxx, unchanged. It drives the same
//   Rust matcher as the code under test, so this compares the connection: positions,
//   flags, continuation, watchers, captures, error text and exceptions.
// - The original engine, boostregex/BoostRegExSearch.cxx on Boost, unchanged. It shares
//   nothing with the code under test and covers the matcher as well.
// tests/sci_regex_oracle_reference.rs drives these and the Rust Document. The build
// defines Scintilla as NotexDocumentOracle, as for native_sci_document_oracle.cxx.

#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <cassert>
#include <climits>

#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
#include <array>
#include <map>
#include <forward_list>
#include <optional>
#include <algorithm>
#include <memory>

#include "ScintillaTypes.h"
#include "ILoader.h"
#include "ILexer.h"

#include "scintilla/src/Debugging.h"
#include "scintilla/src/CharacterType.h"
#include "scintilla/src/CharacterCategoryMap.h"
#include "scintilla/src/Position.h"
#include "scintilla/src/SplitVector.h"
#include "scintilla/src/Partitioning.h"
#include "scintilla/src/RunStyles.h"
#include "scintilla/src/CellBuffer.h"
#include "scintilla/src/PerLine.h"
#include "scintilla/src/CharClassify.h"
#include "scintilla/src/Decoration.h"
#include "scintilla/src/CaseFolder.h"
#include "scintilla/src/Document.h"
#include "scintilla/src/UniConversion.h"
#include "BoostRegexSearch.h"
#include "rust_regex_ffi.h"

#include <boost/regex.hpp>
#include <boost/throw_exception.hpp>

#define CP_UTF8 65001
#define SC_CP_UTF8 65001

namespace Scintilla::Internal {
// In native_sci_document_oracle.cxx: what CreateRegexSearch makes instead of its
// BuiltinRegex.
extern RegexSearchBase *(*regexSearchFactory)(CharClassify *);
RegexSearchBase *CreateNotexSciBridgeRegexSearch(CharClassify *);
RegexSearchBase *CreateNotexSciBoostRegexSearch(CharClassify *);
}

// The names below also exist in native_regex_controller_reference.cxx with another
// Document.
#define UTF8DocumentIterator NotexSciUTF8DocumentIterator
#define AnsiDocumentIterator NotexSciAnsiDocumentIterator
#include "UTF8DocumentIterator.h"
#include "AnsiDocumentIterator.h"
#include "regex_search_iterator_original.inc"
#define BoostRegexSearch NotexSciBoostRegexSearch
#define CreateRegexSearch CreateNotexSciBoostRegexSearch
#define g_exceptionMessage notexSciBoostExceptionMessage
#include "regex_search_original.inc"
#undef g_exceptionMessage
#undef CreateRegexSearch
#undef BoostRegexSearch
#undef AnsiDocumentIterator
#undef UTF8DocumentIterator
#define CreateRegexSearch CreateNotexSciBridgeRegexSearch
#define g_exceptionMessage notexSciBridgeExceptionMessage
#include "regex_search_owned.inc"
#undef g_exceptionMessage
#undef CreateRegexSearch

namespace {

constexpr int engineBridge = 0;

struct Engine {
	int kind;
	std::unique_ptr<RegexSearchBase> search;
};

struct Host {
	int kind;
	Document *document;
};

auto Factory(int kind) noexcept {
	return kind == engineBridge ? Scintilla::Internal::CreateNotexSciBridgeRegexSearch : Scintilla::Internal::CreateNotexSciBoostRegexSearch;
}

}

extern "C" {

// A document whose own searches use the engine `kind`: 0 the bridge, 1 Boost.
void *notex_sci_regex_doc_new(int codePage, int kind) noexcept {
	Document *document = new Document(Scintilla::DocumentOption::Default);
	document->AddRef();
	document->SetDBCSCodePage(codePage);
	return new Host{kind, document};
}

void notex_sci_regex_doc_free(void *host) noexcept {
	Host *h = static_cast<Host *>(host);
	h->document->Release();
	delete h;
}

void notex_sci_regex_doc_edit(void *host, int op, ptrdiff_t a, ptrdiff_t b, const char *text) noexcept {
	Document &d = *static_cast<Host *>(host)->document;
	switch (op) {
	case 0: d.InsertString(a, text, b); break;
	case 1: d.DeleteChars(a, b); break;
	case 2: d.Undo(); break;
	case 3: d.Redo(); break;
	case 4: d.SetDBCSCodePage(static_cast<int>(a)); break;
	case 5: d.BeginUndoAction(); break;
	case 6: d.EndUndoAction(); break;
	default: std::abort();
	}
}

ptrdiff_t notex_sci_regex_doc_text(void *host, char *buffer, ptrdiff_t capacity) noexcept {
	const Document &d = *static_cast<Host *>(host)->document;
	if (d.Length() <= capacity)
		d.GetCharRange(buffer, 0, d.Length());
	return d.Length();
}

void *notex_sci_regex_engine_new(int kind) noexcept {
	return new Engine{kind, std::unique_ptr<RegexSearchBase>(Factory(kind)(nullptr))};
}

void notex_sci_regex_engine_free(void *engine) noexcept {
	delete static_cast<Engine *>(engine);
}

// With the document's own engine when `engine` is null. Status: 0 returned, 2
// std::runtime_error, 4 any other exception.
ptrdiff_t notex_sci_regex_find(void *engine, void *host, ptrdiff_t from, ptrdiff_t to, const char *pattern, int flags, ptrdiff_t *length, int *status) noexcept {
	Host &h = *static_cast<Host *>(host);
	const Scintilla::FindOption options = static_cast<Scintilla::FindOption>(flags);
	*status = 0;
	ptrdiff_t found = 0;
	Sci::Position matched = *length;
	try {
		if (engine) {
			const bool sensitive = Scintilla::FlagSet(options, Scintilla::FindOption::MatchCase);
			found = static_cast<Engine *>(engine)->search->FindText(h.document, from, to, pattern, sensitive, false, false, options, &matched);
		} else {
			Scintilla::Internal::regexSearchFactory = Factory(h.kind);
			found = h.document->FindText(from, to, pattern, options, &matched);
		}
	} catch (const std::runtime_error &) {
		*status = 2;
	} catch (...) {
		*status = 4;
	}
	Scintilla::Internal::regexSearchFactory = nullptr;
	*length = matched;
	return found;
}

// Null without an exception when the document never searched.
const char *notex_sci_regex_substitute(void *engine, void *host, const char *text, ptrdiff_t *length, int *status) noexcept {
	Host &h = *static_cast<Host *>(host);
	*status = 0;
	const char *substituted = nullptr;
	Sci::Position count = *length;
	try {
		if (engine)
			substituted = static_cast<Engine *>(engine)->search->SubstituteByPosition(h.document, text, &count);
		else
			substituted = h.document->SubstituteByPosition(text, &count);
	} catch (const std::runtime_error &) {
		*status = 2;
	} catch (...) {
		*status = 4;
	}
	*length = count;
	return substituted;
}

// g_exceptionMessage of the engine `kind`.
const char *notex_sci_regex_error(int kind) noexcept {
	return (kind == engineBridge ? notexSciBridgeExceptionMessage : notexSciBoostExceptionMessage).c_str();
}

}

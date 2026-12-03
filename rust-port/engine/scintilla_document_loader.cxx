// Detached loader for a large UTF-8 document without changing any editor view.
#include <algorithm>
#include <array>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <forward_list>
#include <map>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

#include "ScintillaTypes.h"
#include "ILoader.h"
#include "ILexer.h"
#include "Debugging.h"
#include "CharacterCategoryMap.h"
#include "Position.h"
#include "SplitVector.h"
#include "Partitioning.h"
#include "RunStyles.h"
#include "CellBuffer.h"
#include "PerLine.h"
#include "CharClassify.h"
#include "Decoration.h"
#include "CaseFolder.h"
#include "Document.h"

using Scintilla::IDocumentEditable;
using Scintilla::ILoader;
using Scintilla::Internal::Document;

extern "C" ILoader *notex_utf8_loader_create(Sci::Position capacity, bool unstyled) noexcept {
	try {
		constexpr auto large = static_cast<Scintilla::DocumentOption>(
			static_cast<int>(Scintilla::DocumentOption::StylesNone) |
			static_cast<int>(Scintilla::DocumentOption::TextLarge));
		auto document = std::make_unique<Document>(unstyled ? large : Scintilla::DocumentOption::Default);
		document->Allocate(capacity);
		document->SetUndoCollection(false);
		document->AddRef();
		return document.release();
	} catch (...) {
		return nullptr;
	}
}

extern "C" int notex_utf8_loader_append(ILoader *loader, const char *bytes, Sci::Position length) noexcept {
	try {
		return loader->AddData(bytes, length);
	} catch (...) {
		return static_cast<int>(Scintilla::Status::Failure);
	}
}

extern "C" void *notex_utf8_loader_finish(ILoader *loader, unsigned char eol) noexcept {
	try {
		auto *document = static_cast<Document *>(loader);
		document->eolMode = static_cast<Scintilla::EndOfLine>(eol);
		document->SetUndoCollection(true);
		document->DeleteUndoHistory();
		document->SetSavePoint();
		return loader->ConvertToDocument();
	} catch (...) {
		return nullptr;
	}
}

extern "C" void notex_utf8_loader_discard(ILoader *loader) noexcept {
	try {
		loader->Release();
	} catch (...) {
	}
}

extern "C" void notex_utf8_loaded_document_release(IDocumentEditable *document) noexcept {
	try {
		document->Release();
	} catch (...) {
	}
}

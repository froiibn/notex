// Native iterator class/storage adapter. Algorithms live in native_regex_policy.rs.
// Original interface: boostregex/UTF8DocumentIterator.*, GPL-2.0-or-later.
#include <algorithm>
#include <cassert>
#include <cstring>
#include <map>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
#include "ILoader.h"
#include "ILexer.h"
#include "Scintilla.h"
#include "ScintillaTypes.h"
#include "ScintillaMessages.h"
#include "Debugging.h"
#include "Geometry.h"
#include "Platform.h"
#include "CharacterCategoryMap.h"
#include "Position.h"
#include "SplitVector.h"
#include "Partitioning.h"
#include "RunStyles.h"
#include "CellBuffer.h"
#include "CharClassify.h"
#include "Decoration.h"
#include "CaseFolder.h"
#include "Document.h"
#include "UTF8DocumentIterator.h"
#include "regex_policy_ffi.h"
using namespace Scintilla::Internal;

namespace {
unsigned char ReadRegexByte(void *document, ptrdiff_t position) noexcept {
	return static_cast<unsigned char>(static_cast<Document *>(document)->CharAt(position));
}
}

UTF8DocumentIterator::UTF8DocumentIterator(Document *doc, Sci::Position pos, Sci::Position end) :
	m_pos(pos), m_end(end), m_characterIndex(0), m_doc(doc) {
	PLATFORM_ASSERT(m_pos <= m_end);
	NotexRegexUtf16Cursor cursor{m_pos, m_end, {}, 0, 0, 0};
	notex_regex_utf16_cursor(&cursor, 0, m_doc, ReadRegexByte);
	m_pos = cursor.position;
	m_character[0] = cursor.characters[0]; m_character[1] = cursor.characters[1];
	m_characterIndex = cursor.index; m_utf8Length = cursor.utf8Length; m_utf16Length = cursor.utf16Length;
}
UTF8DocumentIterator::UTF8DocumentIterator(const UTF8DocumentIterator &copy) :
	m_pos(copy.m_pos), m_end(copy.m_end), m_characterIndex(copy.m_characterIndex),
	m_utf8Length(copy.m_utf8Length), m_utf16Length(copy.m_utf16Length), m_doc(copy.m_doc) {
	PLATFORM_ASSERT(m_pos <= m_end);
	m_character[0] = copy.m_character[0]; m_character[1] = copy.m_character[1];
	if (m_pos > m_end) m_pos = m_end;
}
UTF8DocumentIterator &UTF8DocumentIterator::operator++() {
	PLATFORM_ASSERT(m_pos < m_end);
	NotexRegexUtf16Cursor cursor{m_pos, m_end, {static_cast<uint16_t>(m_character[0]), static_cast<uint16_t>(m_character[1])},
		m_characterIndex, m_utf8Length, m_utf16Length};
	notex_regex_utf16_cursor(&cursor, 1, m_doc, ReadRegexByte);
	m_pos = cursor.position;
	m_character[0] = cursor.characters[0]; m_character[1] = cursor.characters[1];
	m_characterIndex = cursor.index; m_utf8Length = cursor.utf8Length; m_utf16Length = cursor.utf16Length;
	return *this;
}
UTF8DocumentIterator &UTF8DocumentIterator::operator--() {
	NotexRegexUtf16Cursor cursor{m_pos, m_end, {static_cast<uint16_t>(m_character[0]), static_cast<uint16_t>(m_character[1])},
		m_characterIndex, m_utf8Length, m_utf16Length};
	notex_regex_utf16_cursor(&cursor, 2, m_doc, ReadRegexByte);
	m_pos = cursor.position;
	m_character[0] = cursor.characters[0]; m_character[1] = cursor.characters[1];
	m_characterIndex = cursor.index; m_utf8Length = cursor.utf8Length; m_utf16Length = cursor.utf16Length;
	return *this;
}
void UTF8DocumentIterator::readCharacter() {
	NotexRegexUtf16Cursor cursor{m_pos, m_end, {static_cast<uint16_t>(m_character[0]), static_cast<uint16_t>(m_character[1])},
		m_characterIndex, m_utf8Length, m_utf16Length};
	notex_regex_utf16_cursor(&cursor, 3, m_doc, ReadRegexByte);
	m_character[0] = cursor.characters[0]; m_character[1] = cursor.characters[1];
	m_characterIndex = cursor.index; m_utf8Length = cursor.utf8Length; m_utf16Length = cursor.utf16Length;
}
const unsigned char UTF8DocumentIterator::m_firstByteMask[7] = {0x7F, 0x3F, 0x1F, 0x0F, 0x07, 0x03, 0x01};

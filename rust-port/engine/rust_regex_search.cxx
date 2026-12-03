// RegexSearchBase/DocWatcher ABI and native document calls only. Compilation,
// matching, continuation and replacement algorithms are Rust-owned.
#include <algorithm>
#include <array>
#include <cstdlib>
#include <map>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
#include "Scintilla.h"
#include "ScintillaTypes.h"
#include "ScintillaMessages.h"
#include "Debugging.h"
#include "Geometry.h"
#include "Platform.h"
#include "ILoader.h"
#include "ILexer.h"
#include "Position.h"
#include "UniqueString.h"
#include "SplitVector.h"
#include "Partitioning.h"
#include "RunStyles.h"
#include "ContractionState.h"
#include "CellBuffer.h"
#include "CharClassify.h"
#include "Decoration.h"
#include "CaseFolder.h"
#include "CharacterCategoryMap.h"
#include "Document.h"
#include "rust_regex_ffi.h"

using namespace Scintilla::Internal;
std::string g_exceptionMessage;
namespace {
unsigned char Byte(void *document,ptrdiff_t position) noexcept {return static_cast<unsigned char>(static_cast<Document *>(document)->CharAt(position));}
void Copy(void *document,ptrdiff_t position,unsigned char *output,size_t length) noexcept {static_cast<Document *>(document)->GetCharRange(reinterpret_cast<char *>(output),position,static_cast<ptrdiff_t>(length));}
ptrdiff_t Query(void *document,unsigned int operation,ptrdiff_t position) noexcept {
	auto *doc=static_cast<Document *>(document);
	switch(operation){case 0:return doc->NextPosition(position,1);case 1:return doc->MovePositionOutsideChar(position,1,false);case 2:return doc->Length();case 3:return doc->CodePage();default:return 0;}
}
class RustRegexSearch final:public RegexSearchBase {
	void *state=notex_regex_new();
	class Watcher final:private DocWatcher {
		RustRegexSearch *owner;
		unsigned int mode;
		Document *document=nullptr;
	public:
		Watcher(RustRegexSearch *owner_,unsigned int mode_):owner(owner_),mode(mode_){}
		~Watcher(){Set(nullptr);}
		Document *Get()const noexcept{return document;}
		void Set(Document *next){if(next!=document){if(document)document->RemoveWatcher(this,nullptr);document=next;if(document)document->AddWatcher(this,nullptr);}}
	private:
		void NotifyDeleted(Document *deleted,void *) noexcept override {if(deleted==document){document=nullptr;notex_regex_deleted_document(owner->state,deleted);}}
		void NotifyModified(Document *modified,DocModification change,void *) override {if(mode==0)notex_regex_modified_document(owner->state,modified,static_cast<unsigned int>(change.modificationType),change.position,change.length);}
		void NotifyModifyAttempt(Document *,void *) override {}
		void NotifySavePoint(Document *,void *,bool) override {}
		void NotifyStyleNeeded(Document *,void *,Sci::Position) override {}
		void NotifyErrorOccurred(Document *,void *,Scintilla::Status) override {}
		void NotifyGroupCompleted(Document *,void *) noexcept override {}
	};
	std::array<Watcher,3> watchers{{Watcher(this,0),Watcher(this,1),Watcher(this,2)}};
public:
	~RustRegexSearch() override {for(auto &watcher:watchers)watcher.Set(nullptr);notex_regex_drop(state);}
	Sci::Position FindText(Document *document,Sci::Position first,Sci::Position last,const char *pattern,bool sensitive,bool,bool,Scintilla::FindOption flags,Sci::Position *length) override {
		g_exceptionMessage.clear();
		const auto found=notex_regex_find(state,document,first,last,pattern,sensitive,static_cast<unsigned int>(flags),length,Byte,Query,Copy);
		g_exceptionMessage=notex_regex_error(state);
		for(unsigned int mode=0;mode<watchers.size();++mode)watchers[mode].Set(static_cast<Document *>(notex_regex_document(state,mode)));
		return found;
	}
	const char *SubstituteByPosition(Document *document,const char *text,Sci::Position *length) override {
		const bool wide=document->CodePage()==65001;
		const char *substituted=notex_regex_substitute(state,watchers[wide?2:1].Get(),wide,text,length,Byte,Query,Copy);
		if(!substituted){g_exceptionMessage=notex_regex_error(state);throw std::runtime_error(g_exceptionMessage);}
		return substituted;
	}
};
}
RegexSearchBase *Scintilla::Internal::CreateRegexSearch(CharClassify *) {return new RustRegexSearch();}

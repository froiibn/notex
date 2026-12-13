// Real original and owned RegexSearchBase implementations share a deterministic
// document callback fixture. The real Scintilla/Windows path is verified later.
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdlib>
#include <cstring>
#include <cstdio>
#include <map>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>
#include "ScintillaTypes.h"
#include "Debugging.h"
#include "Position.h"
#include "BoostRegexSearch.h"
#include "rust_regex_ffi.h"
#include <boost/regex.hpp>
#include <boost/throw_exception.hpp>
#define CP_UTF8 65001
#define SC_CP_UTF8 65001

extern "C" {
int notex_scintilla_classify_utf8(const unsigned char *,size_t) noexcept;
size_t notex_scintilla_utf16_length(const char *,size_t) noexcept;
size_t notex_scintilla_utf16_from_utf8(const char *,size_t,wchar_t *,size_t) noexcept;
size_t notex_scintilla_utf8_length(const wchar_t *,size_t) noexcept;
void notex_scintilla_utf8_from_utf16(const wchar_t *,size_t,char *,size_t) noexcept;
}
namespace NotexRegexControllerReferenceScintilla {
using FindOption=Scintilla::FindOption;using ModificationFlags=Scintilla::ModificationFlags;using Status=Scintilla::Status;
namespace Internal {
class Document;
struct CharClassify{};
struct DocModification{ModificationFlags modificationType;Sci::Position position,length;};
class DocWatcher{public:virtual ~DocWatcher()=default;virtual void NotifyDeleted(Document *,void *)noexcept=0;virtual void NotifyModified(Document *,DocModification,void *)=0;virtual void NotifyModifyAttempt(Document *,void *)=0;virtual void NotifySavePoint(Document *,void *,bool)=0;virtual void NotifyStyleNeeded(Document *,void *,Sci::Position)=0;virtual void NotifyErrorOccurred(Document *,void *,Status)=0;virtual void NotifyGroupCompleted(Document *,void *)noexcept=0;};
class Document {
public:
	std::string text;int codepage=65001;std::vector<DocWatcher *> watchers;
	Document(std::string text_,int codepage_):text(std::move(text_)),codepage(codepage_){}
	~Document(){for(auto *watcher:watchers)watcher->NotifyDeleted(this,nullptr);}
	void AddWatcher(DocWatcher *watcher,void *){watchers.push_back(watcher);}
	void RemoveWatcher(DocWatcher *watcher,void *){watchers.erase(std::remove(watchers.begin(),watchers.end(),watcher),watchers.end());}
	char CharAt(Sci::Position pos)const noexcept{return pos>=0&&pos<static_cast<Sci::Position>(text.size())?text[pos]:0;}
	void GetCharRange(char *out,Sci::Position position,Sci::Position length)const noexcept{std::memcpy(out,text.data()+position,static_cast<size_t>(length));}
	int CodePage()const noexcept{return codepage;}
	Sci::Position Length()const noexcept{return text.size();}
	Sci::Position NextPosition(Sci::Position pos,int)const noexcept{
		if(pos<0||pos>=Length())return pos+1;
        if(codepage==949)return pos+((static_cast<unsigned char>(CharAt(pos))>=0x81&&static_cast<unsigned char>(CharAt(pos))<=0xFE&&pos+1<Length())?2:1);
        if(codepage!=65001)return pos+1;
		const int type=notex_scintilla_classify_utf8(reinterpret_cast<const unsigned char *>(text.data()+pos),text.size()-pos);
		return pos+((type&8)?1:(type&7));
	}
	Sci::Position MovePositionOutsideChar(Sci::Position pos,int,bool)const noexcept{
		if(pos<=0||pos>=Length())return pos;
        if(codepage==949){for(Sci::Position at=0;at<pos;){const auto after=NextPosition(at,1);if(after>pos)return after;at=after;}return pos;}
        if(codepage!=65001)return pos;
        auto start=pos;
		while(start>0&&(static_cast<unsigned char>(CharAt(start))&0xC0)==0x80)--start;
		if(start==pos)return pos;
		const auto after=NextPosition(start,1);
		return after>pos?after:pos;
	}
	void Change(Sci::Position pos,Sci::Position removed,const std::string &insert){
		if(removed){text.erase(pos,removed);for(auto *watcher:watchers)watcher->NotifyModified(this,{ModificationFlags::DeleteText,pos,removed},nullptr);}
		if(!insert.empty()){text.insert(pos,insert);for(auto *watcher:watchers)watcher->NotifyModified(this,{ModificationFlags::InsertText,pos,static_cast<Sci::Position>(insert.size())},nullptr);}
	}
	void UndoNotice(){for(auto *watcher:watchers)watcher->NotifyModified(this,{ModificationFlags::Undo,0,0},nullptr);}
};
class RegexSearchBase{public:virtual ~RegexSearchBase()=default;virtual Sci::Position FindText(Document *,Sci::Position,Sci::Position,const char *,bool,bool,bool,FindOption,Sci::Position *)=0;virtual const char *SubstituteByPosition(Document *,const char *,Sci::Position *)=0;};
RegexSearchBase *CreateNotexOriginalRegexSearch(CharClassify *);
RegexSearchBase *CreateNotexOwnedRegexSearch(CharClassify *);
size_t UTF16Length(std::string_view text){return notex_scintilla_utf16_length(text.data(),text.size());}
void UTF16FromUTF8(std::string_view text,wchar_t *out,size_t capacity){notex_scintilla_utf16_from_utf8(text.data(),text.size(),out,capacity);}
size_t UTF8Length(std::wstring_view text){return notex_scintilla_utf8_length(text.data(),text.size());}
void UTF8FromUTF16(std::wstring_view text,char *out,size_t capacity){notex_scintilla_utf8_from_utf16(text.data(),text.size(),out,capacity);}
}
}
#define Scintilla NotexRegexControllerReferenceScintilla
#define UTF8DocumentIterator NotexOriginalRegexDocumentIterator
#include "UTF8DocumentIterator.h"
#include "AnsiDocumentIterator.h"
#include "regex_search_iterator_original.inc"
#define BoostRegexSearch NotexOriginalBoostRegexSearch
#define CreateRegexSearch CreateNotexOriginalRegexSearch
#define g_exceptionMessage notex_original_regex_exception
#include "regex_search_original.inc"
#undef g_exceptionMessage
#undef CreateRegexSearch
#undef BoostRegexSearch
#undef UTF8DocumentIterator
#define CreateRegexSearch CreateNotexOwnedRegexSearch
#define g_exceptionMessage notex_owned_regex_exception
#include "regex_search_owned.inc"
#undef g_exceptionMessage
#undef CreateRegexSearch
#undef Scintilla

namespace {
namespace Ref=NotexRegexControllerReferenceScintilla::Internal;
bool Replacement(Ref::RegexSearchBase &a,Ref::Document &first,Ref::RegexSearchBase &b,Ref::Document &second,const char *replacement){
	Sci::Position firstLength=197,secondLength=197;std::string expected,actual;bool failA=false,failB=false;
	try{const char *text=a.SubstituteByPosition(&first,replacement,&firstLength);if(text)expected.assign(text,firstLength);else failA=true;}catch(...){failA=true;}
	try{const char *text=b.SubstituteByPosition(&second,replacement,&secondLength);if(text)actual.assign(text,secondLength);else failB=true;}catch(...){failB=true;}
	if(failA!=failB||(!failA&&(expected!=actual||firstLength!=secondLength))){std::fprintf(stderr,"controller replacement mismatch fmt=%s failure=%d/%d text=%s/%s length=%lld/%lld\n",replacement,failA,failB,expected.c_str(),actual.c_str(),static_cast<long long>(firstLength),static_cast<long long>(secondLength));return false;}return true;
}
bool Find(Ref::RegexSearchBase &a,Ref::Document &first,Ref::RegexSearchBase &b,Ref::Document &second,Sci::Position start,Sci::Position end,const char *pattern,unsigned int flags,Sci::Position &position,Sci::Position &length){
	Sci::Position expectedLength=197,actualLength=197;
	const auto expected=a.FindText(&first,start,end,pattern,true,false,false,static_cast<Scintilla::FindOption>(flags),&expectedLength);
	const auto actual=b.FindText(&second,start,end,pattern,true,false,false,static_cast<Scintilla::FindOption>(flags),&actualLength);
	if(expected!=actual||expectedLength!=actualLength){std::fprintf(stderr,"controller find mismatch cp=%d pat=%s start=%lld end=%lld flags=%x result=%lld/%lld length=%lld/%lld\n",first.codepage,pattern,static_cast<long long>(start),static_cast<long long>(end),flags,static_cast<long long>(expected),static_cast<long long>(actual),static_cast<long long>(expectedLength),static_cast<long long>(actualLength));return false;}
	position=actual;length=actualLength;return true;
}
bool Cases(){
	const std::vector<std::string> patterns={"", "a", "(a)", "a*", "a*?", "^", "$", "\\b", ".", "(a|b)", "(?<first>a)(b)?", "a\\Kb", "(?<p>a(?&p)?b)", "(a)(?1)", "(?|(a)|(b))\\1", "a(*SKIP)(*FAIL)|b", "("};
	for(int cp:{0,65001})for(const auto &text:std::vector<std::string>{"", "ab aab", "a\r\nb\na", "한글é😀ab", "aabb"})for(const auto &pattern:patterns)for(unsigned int flags:{0u,0x20000000u,0x40000000u,0x80000000u,0xC8000000u,0x50000000u})for(bool backward:{false,true}){
        // Original Win32 ANSI traits bulk GetStringTypeExA leaves high-byte
        // DBCS entries indeterminate (placement-poison proof recorded separately).
        // Never compare deterministic Rust guards with uninitialized native data.
        if(cp==0&&pattern=="\\b"&&std::any_of(text.begin(),text.end(),[](char c){return static_cast<unsigned char>(c)>=128;}))continue;
		Ref::Document native(text,cp),rust(text,cp);
		std::unique_ptr<Ref::RegexSearchBase>a(Ref::CreateNotexOriginalRegexSearch(nullptr)),b(Ref::CreateNotexOwnedRegexSearch(nullptr));
		auto start=backward?native.Length():0;auto end=backward?0:native.Length();
		for(int repeat=0;repeat<4;++repeat){Sci::Position position,length;if(!Find(*a,native,*b,rust,start,end,pattern.c_str(),flags,position,length))return false;if(position<0)break;
			for(const char *replacement:{"literal","$0","$1|$2|$+{first}","$`|$'", "(?1YES:NO)","\\U$0\\E"})if(!Replacement(*a,native,*b,rust,replacement)){std::fprintf(stderr,"context cp=%d pattern=%s text=%s flags=%x backwards=%d iteration=%d\n",cp,pattern.c_str(),text.c_str(),flags,backward,repeat);return false;}
			start=backward?position:position+length;
		}
	}
	return true;
}
bool Ranges(){
    const std::vector<std::string> patterns={"", "^", "$", "\\A", "\\z", "\\Z", "\\G", "a*", "a+$", ".+", ".*?", "(.+)", "(.)+", "(?i)^a", "(?i:a)$", "(?<=a)b", "(?<!a)b", "\\b", "\\<", "\\>", "(?=b)", "(?>a(b))c|a", "(?<x>a)(?&x)", "(?<x>a(?&x)?b)", "[ab]{1,3}", "[^a]+", "\\R", "\\X", "a\\Kb", "(?|(a)|(b))\\1"};
    for(int cp:{0,949,65001})for(const auto &text:std::vector<std::string>{"ab aab", "a\r\nb\na", "한글é😀ab", "aabb",std::string("a\xB0\xA1" "b",4)})for(const auto &pattern:patterns){
        if(cp==65001&&pattern=="\\b"&&text==std::string("a\xB0\xA1" "b",4))continue; // See Malformed.
        if(cp!=65001&&std::any_of(text.begin(),text.end(),[](char c){return static_cast<unsigned char>(c)>=128;})&&(pattern=="\\b"||pattern=="\\<"||pattern=="\\>"))continue;
        for(Sci::Position first=0;first<=static_cast<Sci::Position>(text.size());++first)for(Sci::Position last=0;last<=static_cast<Sci::Position>(text.size());++last){
            Ref::Document native(text,cp),rust(text,cp);
            std::unique_ptr<Ref::RegexSearchBase>a(Ref::CreateNotexOriginalRegexSearch(nullptr)),b(Ref::CreateNotexOwnedRegexSearch(nullptr));
            Sci::Position position,length;
            if(!Find(*a,native,*b,rust,first,last,pattern.c_str(),0x20000000,position,length)){for(unsigned char c:text)std::fprintf(stderr,"%02x",c);std::fprintf(stderr,"\n");return false;}
            // Malformed UTF8 can leave original raw capture begin after end, whose
            // formatter loops without bound; find parity remains checked above.
            if(position>=0&&!(cp==65001&&text==std::string("a\xB0\xA1" "b",4)))for(const char *replacement:{"$0|$1|$2", "$`|$'", "(?1YES:NO)"})if(!Replacement(*a,native,*b,rust,replacement)){std::fprintf(stderr,"range context cp=%d pattern=%s first=%lld last=%lld\n",cp,pattern.c_str(),static_cast<long long>(first),static_cast<long long>(last));return false;}
        }
    }
    return true;
}
// In malformed UTF8 the original steps back to positions that it never visited, even before
// the start of the match or of the text, after a greedy repeat and for \\b and \\B. It then
// reports matches that are wrong or end before they start. The owned engine returns to the
// positions it visited, so its oracle is the original with an expression that means the same
// and does not step back: no text here has more than the five characters of the alternatives.
bool Malformed(){
    const std::vector<std::pair<std::string,std::string>> patterns={{".*z","(?:.....|....|...|..|.|)z"},{".+a","(?:.....|....|...|..|.)a"},{"[^z]*[^a]","(?:[^z]{5}|[^z]{4}|[^z]{3}|[^z]{2}|[^z]|)[^a]"},{".{1,3}a","(?:...|..|.)a"},{"a.*a","a(?:.....|....|...|..|.|)a"},{"^.*z","^(?:.....|....|...|..|.|)z"},{"(.*)\\1","(.....|....|...|..|.|)\\1"},{"\\b","(?=\\b)"},{"\\B","(?=\\B)"},{"a\\b.","a(?=\\b)."},{".*?z",".*?z"},{"(.)*z","(.)*z"},{"^a","^a"},{".$",".$"},{"(?<=a).","(?<=a)."},{"(?<!a).","(?<!a)."},{"\\<.","\\<."}};
    const std::string bytes="az\n\x80\xA9\xC3\xE2\xF0";
    for(const auto &pattern:patterns){
        std::unique_ptr<Ref::RegexSearchBase>a(Ref::CreateNotexOriginalRegexSearch(nullptr)),b(Ref::CreateNotexOwnedRegexSearch(nullptr));
        for(size_t length=0,count=1;length<=5;++length,count*=bytes.size())for(size_t number=0;number<count;++number){
            std::string text;for(size_t rest=number,at=0;at<length;++at,rest/=bytes.size())text.push_back(bytes[rest%bytes.size()]);
            Ref::Document native(text,65001),rust(text,65001);
            for(Sci::Position first=0;first<=std::min<Sci::Position>(1,native.Length());++first){
                Sci::Position expectedLength=197,actualLength=197;
                const auto expected=a->FindText(&native,first,native.Length(),pattern.second.c_str(),true,false,false,static_cast<Scintilla::FindOption>(0x20000000),&expectedLength);
                const auto actual=b->FindText(&rust,first,rust.Length(),pattern.first.c_str(),true,false,false,static_cast<Scintilla::FindOption>(0x20000000),&actualLength);
                if(expected!=actual||expectedLength!=actualLength){std::fprintf(stderr,"malformed find mismatch pat=%s start=%lld result=%lld/%lld length=%lld/%lld text=",pattern.first.c_str(),static_cast<long long>(first),static_cast<long long>(expected),static_cast<long long>(actual),static_cast<long long>(expectedLength),static_cast<long long>(actualLength));for(unsigned char c:text)std::fprintf(stderr,"%02x",c);std::fprintf(stderr,"\n");return false;}
            }
        }
    }
    return true;
}
bool Large(){
    for(int cp:{0,65001}){
        const std::string text=std::string(4*1024*1024,'a')+"b\n";
        for(const char *pattern:{"a+$", "a+b", "a{1,3}b", "z+", "^a+", "a*(b)", "(?<=a)b"}){
            Ref::Document native(text,cp),rust(text,cp);
            std::unique_ptr<Ref::RegexSearchBase>a(Ref::CreateNotexOriginalRegexSearch(nullptr)),b(Ref::CreateNotexOwnedRegexSearch(nullptr));
            Sci::Position position,length;
            std::fprintf(stderr,"LARGE cp=%d pattern=%s\n",cp,pattern);
            if(!Find(*a,native,*b,rust,0,native.Length(),pattern,0x20000000,position,length))return false;
            if(position>=0&&!Replacement(*a,native,*b,rust,"$1"))return false;
            if(!Find(*a,native,*b,rust,native.Length()-8,native.Length(),pattern,0x20000000,position,length))return false;
        }
    }
    return true;
}
bool Edits(){
	for(int cp:{0,65001})for(const char *pattern:{"a*","(a)","^","(?<name>a)b"})for(unsigned int flags:{0x20000000u,0x40000000u,0x80000000u}){
		Ref::Document native("ab aa",cp),rust("ab aa",cp);
		std::unique_ptr<Ref::RegexSearchBase>a(Ref::CreateNotexOriginalRegexSearch(nullptr)),b(Ref::CreateNotexOwnedRegexSearch(nullptr));
		Sci::Position position,length;if(!Find(*a,native,*b,rust,0,native.Length(),pattern,flags,position,length))return false;
		if(position>=0){native.Change(position,length,"Z");rust.Change(position,length,"Z");if(!Replacement(*a,native,*b,rust,"$0|$1"))return false;
			if(!Find(*a,native,*b,rust,position+1,native.Length(),pattern,flags,position,length))return false;}
		native.UndoNotice();rust.UndoNotice();if(!Find(*a,native,*b,rust,0,native.Length(),pattern,flags,position,length))return false;
	}
	return true;
}
}
extern "C" bool notex_compare_regex_controller_reference(){if(!Cases()||!Ranges()||!Malformed()||!Edits())return false;std::fprintf(stderr,"RANGES PASS\n");if(!Large())return false;std::puts("PASS original regex controller: UTF8/ANSI ranges, forward/backward/empty modes, replacements, document notifications and edits");return true;}

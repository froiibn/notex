#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <cassert>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <set>
#include <share.h>
#include <string_view>
#include <map>
#include <stdexcept>
#include "PluginInterface.h"
#include "ILexer.h"
#include "SciLexer.h"
#include "Lexilla.h"
#include "PropSetSimple.h"
#include "WordList.h"
#include "LexAccessor.h"
#include "Accessor.h"
#include "LexerModule.h"
#include "DefaultLexer.h"

static NppData host{};
static int live{};
static FuncItem commands[1]{};
static FILE* trace{};
static constexpr const char* names[] = {"notex_fixture_alpha", "notex_fixture_beta"};

static void event(const char* action, const char* name, intptr_t detail) {
    if (!trace)
        return;
    std::fprintf(trace, "%s %s %lld\n", action, name, static_cast<long long>(detail));
    std::fflush(trace);
}

class FixtureLexer final : public Lexilla::DefaultLexer {
    const char* name;
    int selected;
    std::set<std::string> keywords;
    bool folding{};
public:
    explicit FixtureLexer(int selected_) : DefaultLexer(names[selected_], 250 + selected_),
        name(names[selected_]), selected(selected_) {
        event("create", name, ++live);
    }
    ~FixtureLexer() override { event("release", name, --live); }
    Sci_Position SCI_METHOD WordListSet(int index, const char* words) override {
        if (index != 0 || !words)
            return -1;
        const std::string_view all(words);
        size_t start = 0;
        while (start < all.size()) {
            const size_t end = all.find(' ', start);
            keywords.emplace(all.substr(start, end == all.npos ? end : end - start));
            if (end == all.npos)
                break;
            start = end + 1;
        }
        event("keywords", name, keywords.contains("fixture_word") && keywords.contains("user_word"));
        return 0;
    }
    Sci_Position SCI_METHOD PropertySet(const char* key, const char* value) override {
        if (!std::strcmp(key, "fold"))
            folding = !std::strcmp(value, "1");
        return 0;
    }
    const char* SCI_METHOD PropertyGet(const char* key) override {
        return !std::strcmp(key, "fold") && folding ? "1" : "";
    }
    void SCI_METHOD Lex(Sci_PositionU start, Sci_Position length, int, Scintilla::IDocument* document) override {
        std::string content(static_cast<size_t>(length), '\0');
        document->GetCharRange(content.data(), start, length);
        std::string styles(static_cast<size_t>(length), static_cast<char>(42 + selected));
        for (const auto& keyword : keywords)
            for (size_t at = content.find(keyword); at != content.npos; at = content.find(keyword, at + keyword.size()))
                styles.replace(at, keyword.size(), keyword.size(), static_cast<char>(51));
        document->StartStyling(start);
        document->SetStyles(length, styles.data());
    }
    void SCI_METHOD Fold(Sci_PositionU start, Sci_Position, int, Scintilla::IDocument* document) override {
        if (folding)
            document->SetLevel(document->LineFromPosition(start), SC_FOLDLEVELBASE | SC_FOLDLEVELHEADERFLAG);
    }
};

static bool fault(const char* value) {const auto mode=std::getenv("NOTEX_EXTERNAL_FAULT");return mode && !std::strcmp(mode,value);}
extern "C" int LEXILLA_CALL GetLexerCount() {
    if(fault("count-throw"))throw std::runtime_error("private count fault");
    if(fault("count-negative"))return -1;
    return 2;
}
extern "C" void LEXILLA_CALL GetLexerName(unsigned index, char* output, int length) {
    if(fault("name-throw"))throw std::runtime_error("private name fault");
    if (index < 2 && length > 0)
        strncpy_s(output, length, names[index], _TRUNCATE);
}
extern "C" ILexer5* LEXILLA_CALL CreateLexer(const char* name) {
    if(fault("factory-throw"))throw std::runtime_error("private factory fault");
    if(fault("factory-null"))return nullptr;
    for (int i = 0; i < 2; ++i)
        if (!std::strcmp(names[i], name))
            return new FixtureLexer(i);
    return nullptr;
}

static bool menuHas(HMENU menu, UINT command) {
    const int count = GetMenuItemCount(menu);
    for (int i = 0; i < count; ++i) {
        if (GetMenuItemID(menu, i) == command || menuHas(GetSubMenu(menu, i), command))
            return true;
    }
    return false;
}

static void verify() {
    int lang = -1;
    const auto app = host._nppHandle;
    SendMessageW(app, NPPM_GETCURRENTLANGTYPE, 0, reinterpret_cast<LPARAM>(&lang));
    const auto buffer = SendMessageW(app, NPPM_GETCURRENTBUFFERID, 0, 0);
    const auto setExternal = SendMessageW(app, NPPM_SETBUFFERLANGTYPE, buffer, L_EXTERNAL);
    wchar_t description[128]{};
    const auto size = SendMessageW(app, NPPM_GETLANGUAGEDESC, L_EXTERNAL, 0);
    wchar_t lexerName[128]{};
    const auto nameSize = SendMessageW(app, NPPM_GETLANGUAGENAME, L_EXTERNAL, 0);
    const bool metadataOk = size > 0 && size < 128
        && SendMessageW(app, NPPM_GETLANGUAGEDESC, L_EXTERNAL, reinterpret_cast<LPARAM>(description)) == size
        && std::wstring_view(description) == L"notex_fixture_alpha"
        && nameSize == size
        && SendMessageW(app, NPPM_GETLANGUAGENAME, L_EXTERNAL, reinterpret_cast<LPARAM>(lexerName)) == size
        && std::wstring_view(lexerName) == description;
    ExternalLexerAutoIndentMode indent{};
    const auto name = reinterpret_cast<WPARAM>(L"notex_fixture_alpha");
    const bool indentOk = SendMessageW(app, NPPM_SETEXTERNALLEXERAUTOINDENTMODE, name, 1) != 0
        && SendMessageW(app, NPPM_GETEXTERNALLEXERAUTOINDENTMODE, name, reinterpret_cast<LPARAM>(&indent)) != 0
        && indent == ExternalLexerAutoIndentMode::C_Like;
    auto sentinel=static_cast<ExternalLexerAutoIndentMode>(77);
    const bool invalidIndentOk = !SendMessageW(app,NPPM_SETEXTERNALLEXERAUTOINDENTMODE,name,3)
        && !SendMessageW(app,NPPM_GETEXTERNALLEXERAUTOINDENTMODE,name,0)
        && !SendMessageW(app,NPPM_GETEXTERNALLEXERAUTOINDENTMODE,reinterpret_cast<WPARAM>(L"missing"),reinterpret_cast<LPARAM>(&sentinel))
        && static_cast<int>(sentinel)==77
        && SendMessageW(app,NPPM_GETEXTERNALLEXERAUTOINDENTMODE,name,reinterpret_cast<LPARAM>(&indent))
        && indent==ExternalLexerAutoIndentMode::C_Like;
    const HMENU menu = reinterpret_cast<HMENU>(SendMessageW(app, NPPM_GETMENUHANDLE, NPPMAINMENU, 0));
    const bool exclusionsOk = menuHas(menu, 46165) && !menuHas(menu, 46166);
    event("query", "language", lang);
    event("query", "setter", setExternal);
    event("query", "metadata", metadataOk);
    event("query", "indent-mode", indentOk);
    event("query", "invalid-indent", invalidIndentOk);
    event("query", "exclusions", exclusionsOk);
}

extern "C" __declspec(dllexport) BOOL isUnicode() { return TRUE; }
extern "C" __declspec(dllexport) const wchar_t* getName() { return L"External Lexer Fixture"; }
extern "C" __declspec(dllexport) void setInfo(NppData data) {
    host = data;
    wchar_t path[32768]{};
    if (GetEnvironmentVariableW(L"NOTEX_LEXER_FIXTURE_LOG", path, 32768))
        trace = _wfsopen(path, L"w", _SH_DENYNO);
    std::wcscpy(commands[0]._itemName, L"Verify external lexer queries");
    commands[0]._pFunc = verify;
}
extern "C" __declspec(dllexport) FuncItem* getFuncsArray(int* size) {
    *size = 1;
    return commands;
}
extern "C" __declspec(dllexport) void beNotified(SCNotification* notification) {
    if (notification->nmhdr.code == NPPN_EXTERNALLEXERBUFFER)
        event("notification", "buffer", notification->nmhdr.idFrom);
    if (notification->nmhdr.code == NPPN_SHUTDOWN)
        event("shutdown", "live", live);
}
extern "C" __declspec(dllexport) LRESULT messageProc(UINT, WPARAM, LPARAM) { return TRUE; }

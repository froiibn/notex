// Validate exported path attributes with the current vendored host parser.
// Compile as x64 with /I PowerEditor/src/pugixml; no vendored files are changed.
#include "pugixml.hpp"
#include <windows.h>
#include <cstdio>
#include <cwchar>
#include <string>

int wmain(int argc, wchar_t **argv) {
    if (argc != 3) return 2;
    pugi::xml_document document;
    if (!document.load_file(argv[1])) return 3;
    const auto session = document.child("NotepadPlus").child("Session");
    for (const auto view : {"mainView", "subView"}) {
        const auto file = session.child(view).child("File");
        if (!file) return 4;
        const auto value = file.attribute("filename").value();
        // Match Parameters.cpp: string2wstring uses Win32 CP_UTF8, flags 0.
        const int count = MultiByteToWideChar(CP_UTF8, 0, value, -1, nullptr, 0);
        if (count <= 0) return 5;
        std::wstring path(count, L'\0');
        MultiByteToWideChar(CP_UTF8, 0, value, -1, path.data(), count);
        if (std::wcscmp(path.c_str(), argv[2])) return 6;
    }
    std::puts("PASS current vendored host parser: both Unicode path attributes");
    return 0;
}

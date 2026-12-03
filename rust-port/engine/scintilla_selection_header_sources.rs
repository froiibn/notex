use std::{fs, path::Path};
fn method(source: &mut String, head: &str, body: &str, constant: bool) {
    let start = source.find(head).expect("selection inline method");
    let brace = start + source[start..].find('{').unwrap();
    let mut depth = 0;
    let mut end = 0;
    for (index, byte) in source.as_bytes()[brace..].iter().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    end = brace + index + 1;
                    break;
                }
            }
            _ => {}
        }
    }
    assert!(end > brace);
    let original = &source[brace + 1..end - 1];
    let replacement = if constant {
        format!("{{if(__builtin_is_constant_evaluated()){{{original}}}else{{{body}}}}}")
    } else {
        format!("{{{body}}}")
    };
    source.replace_range(brace..end, &replacement);
}
fn class(source: &mut String, head: &str, change: impl FnOnce(&mut String)) {
    let first = source.find(head).unwrap();
    let last = first + source[first..].find("\n};").unwrap() + 3;
    let mut body = source[first..last].to_owned();
    change(&mut body);
    source.replace_range(first..last, &body);
}
pub fn generate(repository: &Path, output: &Path) {
    let original = fs::read_to_string(repository.join("scintilla/src/Selection.h"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut source = original.clone();
    class(&mut source, "class SelectionPosition {", |s| {
        method(
            s,
            "constexpr explicit SelectionPosition(Sci::Position position_,",
            "PLATFORM_ASSERT(virtualSpace < 800000000);NotexSelectionHeaderStore(this,notex_selection_header_make(position_,virtualSpace_));",
            true,
        );
        method(
            s,
            "void Reset()",
            "NotexSelectionHeaderStore(this,notex_selection_header_update(NotexSelectionHeaderLoad(this),0,0));",
            false,
        );
        for (head, kind) in [
            ("constexpr bool operator ==", 0),
            ("constexpr bool operator !=", 1),
            ("constexpr bool operator <", 2),
        ] {
            method(
                s,
                head,
                &format!(
                    "return notex_selection_header_compare(NotexSelectionHeaderLoad(this),NotexSelectionHeaderLoad(&other),{kind});"
                ),
                true,
            );
        }
        method(
            s,
            "void SetPosition(",
            "NotexSelectionHeaderStore(this,notex_selection_header_update(NotexSelectionHeaderLoad(this),1,position_));",
            false,
        );
        method(
            s,
            "void SetVirtualSpace(",
            "PLATFORM_ASSERT(virtualSpace_ < 800000000);NotexSelectionHeaderStore(this,notex_selection_header_update(NotexSelectionHeaderLoad(this),2,virtualSpace_));",
            false,
        );
        method(
            s,
            "void Add(",
            "NotexSelectionHeaderStore(this,notex_selection_header_update(NotexSelectionHeaderLoad(this),3,increment));",
            false,
        );
        method(
            s,
            "void AddVirtualSpace(",
            "SetVirtualSpace(notex_selection_header_arithmetic(virtualSpace,increment,false));",
            false,
        );
        method(
            s,
            "bool IsValid()",
            "return notex_selection_header_compare(NotexSelectionHeaderLoad(this),{},3);",
            false,
        );
    });
    class(&mut source, "struct SelectionSegment {", |s| {
        method(
            s,
            "constexpr SelectionSegment(SelectionPosition a, SelectionPosition b)",
            "const auto ordered=notex_selection_header_order({NotexSelectionHeaderLoad(&a),NotexSelectionHeaderLoad(&b)});NotexSelectionHeaderStore(&start,ordered.first);NotexSelectionHeaderStore(&end,ordered.second);",
            true,
        );
        method(
            s,
            "constexpr bool operator ==",
            "return notex_selection_header_pair_compare({NotexSelectionHeaderLoad(&start),NotexSelectionHeaderLoad(&end)},{NotexSelectionHeaderLoad(&other.start),NotexSelectionHeaderLoad(&other.end)},false);",
            true,
        );
        method(
            s,
            "Sci::Position Length()",
            "return notex_selection_header_arithmetic(end.Position(),start.Position(),true);",
            false,
        );
        method(
            s,
            "void Extend(",
            "const auto extended=notex_selection_header_extend({NotexSelectionHeaderLoad(&start),NotexSelectionHeaderLoad(&end)},NotexSelectionHeaderLoad(&p));NotexSelectionHeaderStore(&start,extended.first);NotexSelectionHeaderStore(&end,extended.second);",
            false,
        );
        method(
            s,
            "SelectionSegment Subtract(",
            "SelectionSegment result(start,end);const auto delta=notex_selection_header_arithmetic(0,increment,true);result.start.Add(delta);result.end.Add(delta);return result;",
            false,
        );
    });
    class(&mut source, "struct SelectionRange {", |s| {
        method(
            s,
            "bool operator ==",
            "return notex_selection_header_pair_compare({NotexSelectionHeaderLoad(&caret),NotexSelectionHeaderLoad(&anchor)},{NotexSelectionHeaderLoad(&other.caret),NotexSelectionHeaderLoad(&other.anchor)},false);",
            false,
        );
        method(
            s,
            "bool operator <",
            "return notex_selection_header_pair_compare({NotexSelectionHeaderLoad(&caret),NotexSelectionHeaderLoad(&anchor)},{NotexSelectionHeaderLoad(&other.caret),NotexSelectionHeaderLoad(&other.anchor)},true);",
            false,
        );
        for (head, start) in [
            ("SelectionPosition Start()", true),
            ("SelectionPosition End()", false),
        ] {
            method(
                s,
                head,
                &format!(
                    "SelectionPosition result;NotexSelectionHeaderStore(&result,notex_selection_header_boundary({{NotexSelectionHeaderLoad(&caret),NotexSelectionHeaderLoad(&anchor)}},{start}));return result;"
                ),
                false,
            );
        }
    });
    let at = source.find("namespace Scintilla::Internal {").unwrap();
    source.insert_str(at, DECLARATIONS);
    let end = source.rfind("\n}\n").unwrap();
    source.insert_str(end,"\nstatic_assert(sizeof(SelectionPosition)==sizeof(NotexSelectionHeaderPosition)&&alignof(SelectionPosition)==alignof(NotexSelectionHeaderPosition)&&std::is_standard_layout_v<SelectionPosition>&&std::is_trivially_copyable_v<SelectionPosition>);\nstatic_assert(sizeof(SelectionSegment)==sizeof(NotexSelectionHeaderPair)&&sizeof(SelectionRange)==sizeof(NotexSelectionHeaderPair)&&std::is_trivially_copyable_v<SelectionSegment>&&std::is_trivially_copyable_v<SelectionRange>);\n");
    source.insert_str(
        0,
        "#include <cstddef>\n#include <cstring>\n#include <type_traits>\n",
    );
    fs::write(output.join("Selection.h"), source).unwrap();
    fs::write(output.join("notex_reference_selection_header.h"), original).unwrap();
}
const DECLARATIONS: &str = r#"
#ifndef NOTEX_SELECTION_HEADER_ABI
#define NOTEX_SELECTION_HEADER_ABI
struct NotexSelectionHeaderPosition{ptrdiff_t byte,virtualSpace;};
struct NotexSelectionHeaderPair{NotexSelectionHeaderPosition first,second;};
extern "C" NotexSelectionHeaderPosition notex_selection_header_make(ptrdiff_t,ptrdiff_t)noexcept;
extern "C" NotexSelectionHeaderPosition notex_selection_header_update(NotexSelectionHeaderPosition,int,ptrdiff_t)noexcept;
extern "C" ptrdiff_t notex_selection_header_arithmetic(ptrdiff_t,ptrdiff_t,bool)noexcept;
extern "C" bool notex_selection_header_compare(NotexSelectionHeaderPosition,NotexSelectionHeaderPosition,int)noexcept;
extern "C" bool notex_selection_header_pair_compare(NotexSelectionHeaderPair,NotexSelectionHeaderPair,bool)noexcept;
extern "C" NotexSelectionHeaderPair notex_selection_header_order(NotexSelectionHeaderPair)noexcept;
extern "C" NotexSelectionHeaderPair notex_selection_header_extend(NotexSelectionHeaderPair,NotexSelectionHeaderPosition)noexcept;
extern "C" NotexSelectionHeaderPosition notex_selection_header_boundary(NotexSelectionHeaderPair,bool)noexcept;
inline NotexSelectionHeaderPosition NotexSelectionHeaderLoad(const void *pointer)noexcept{NotexSelectionHeaderPosition value;std::memcpy(&value,pointer,sizeof(value));return value;}
inline void NotexSelectionHeaderStore(void *pointer,NotexSelectionHeaderPosition value)noexcept{std::memcpy(pointer,&value,sizeof(value));}
#endif
"#;

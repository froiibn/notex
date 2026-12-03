use std::{fs, path::Path};
/// Generate the ABI-compatible template header without editing vendored sources.
pub fn generate(repository: &Path, output: &Path) {
    let mut source = fs::read_to_string(repository.join("scintilla/src/SplitVector.h"))
        .expect("original SplitVector")
        .replace("\r\n", "\n");
    for (signature, operation) in [
        ("void GapTo(ptrdiff_t position) noexcept", 0),
        ("void RoomFor(ptrdiff_t insertionLength)", 1),
        ("void Init()", 2),
        ("void ReAllocate(size_t newSize)", 3),
        ("void Insert(ptrdiff_t position, T v)", 4),
        (
            "void InsertValue(ptrdiff_t position, ptrdiff_t insertLength, T v)",
            5,
        ),
        (
            "T *InsertEmpty(ptrdiff_t position, ptrdiff_t insertLength)",
            6,
        ),
        ("void EnsureLength(ptrdiff_t wantedLength)", 7),
        (
            "void InsertFromArray(ptrdiff_t positionToInsert, const T *arr, ptrdiff_t positionFrom, ptrdiff_t insertLength)",
            8,
        ),
        (
            "void DeleteRange(ptrdiff_t position, ptrdiff_t deleteLength)",
            9,
        ),
        (
            "void GetRange(T *buffer, ptrdiff_t position, ptrdiff_t retrieveLength) const",
            10,
        ),
        ("T *BufferPointer()", 11),
        (
            "T *RangePointer(ptrdiff_t position, ptrdiff_t rangeLength) noexcept",
            12,
        ),
        ("const T& ValueAt(ptrdiff_t position) const noexcept", 13),
        (
            "void SetValueAt(ptrdiff_t position, ParamType&& v) noexcept",
            14,
        ),
        ("const T &operator[](ptrdiff_t position) const noexcept", 15),
        ("T &operator[](ptrdiff_t position) noexcept", 16),
        (
            "const T *ElementPointer(ptrdiff_t position) const noexcept",
            17,
        ),
    ] {
        let start = source
            .find(signature)
            .unwrap_or_else(|| panic!("SplitVector method {signature}"));
        let end = start
            + source[start..]
                .find("\n\t}")
                .expect("SplitVector method end")
            + 3;
        let body = if operation >= 13 {
            let bounds = operation < 15;
            let invoke = format!(
                "const ptrdiff_t index=notex_split_index(position,part1Length,gapLength,lengthBody,{bounds});\n"
            );
            let tail = match operation {
                13 => "return index==PTRDIFF_MIN?empty:body[index];",
                14 => {
                    "PLATFORM_ASSERT(index!=PTRDIFF_MIN);if(index!=PTRDIFF_MIN)body[index]=std::forward<ParamType>(v);"
                }
                15 | 16 => "PLATFORM_ASSERT(position>=0&&position<lengthBody);return body[index];",
                _ => "return body.data()+index;",
            };
            format!("{signature} {{\n{invoke}{tail}\n\t}}")
        } else {
            let args = match operation {
                4 | 5 => "nullptr,nullptr,0,&v",
                8 => "nullptr,arr,positionFrom,nullptr",
                10 => "buffer,nullptr,0,nullptr",
                _ => "nullptr,nullptr,0,nullptr",
            };
            let me = if operation == 10 {
                "*const_cast<SplitVector *>(this)"
            } else {
                "*this"
            };
            let element = match operation {
                4 => "c.d.body[c.d.part1Length]=std::move(*c.value);",
                5 => "std::fill_n(c.d.body.data()+c.d.part1Length,b,*c.value);",
                6 => {
                    "{T *ptr=c.d.body.data()+c.d.part1Length;for(ptrdiff_t element=0;element<b;++element,++ptr){T emptyOne={};*ptr=std::move(emptyOne);}}"
                }
                8 => "std::copy_n(c.input+c.from,b,c.d.body.data()+c.d.part1Length);",
                _ => "",
            };
            let copy = if operation == 10 {
                "std::copy_n(d.body.data()+a,b,c.out+last);"
            } else {
                ""
            };
            let callback = CALLBACK
                .replace("ELEMENT_OPERATION", element)
                .replace("COPY_OPERATION", copy);
            let invoke = match operation {
                0 => "notex_split_gap(&context,native,position);",
                1 => "notex_split_room(&context,native,insertionLength);",
                2 => "notex_split_init(&context,native);",
                3 => "notex_split_reallocate(&context,native,newSize);",
                4 => "notex_split_insert(&context,native,position,1,0);",
                5 => "notex_split_insert(&context,native,position,insertLength,1);",
                6 => {
                    "const ptrdiff_t index=notex_split_insert(&context,native,position,insertLength,2);"
                }
                7 => "notex_split_ensure(&context,native,wantedLength);",
                8 => "notex_split_insert(&context,native,positionToInsert,insertLength,3);",
                9 => "notex_split_delete(&context,native,position,deleteLength);",
                10 => "notex_split_range(&context,native,position,retrieveLength);",
                11 => "notex_split_buffer(&context,native);",
                _ => {
                    "const ptrdiff_t index=notex_split_pointer(&context,native,position,rangeLength);"
                }
            };
            let check = if operation == 0 || operation == 12 {
                ""
            } else {
                "if(context.failure)std::rethrow_exception(context.failure);"
            };
            let ret = match operation {
                6 => "return index==PTRDIFF_MIN?nullptr:body.data()+index;",
                11 => "return body.data();",
                12 => "return body.data()+index;",
                _ => "",
            };
            format!(
                "{signature} {{\nstruct Context {{SplitVector &d;T *out;const T *input;ptrdiff_t from;T *value;std::exception_ptr failure;}};\nContext context{{{me},{args},{{}}}};\n{callback}\n{invoke}\n{check}\n{ret}\n\t}}"
            )
        };
        source.replace_range(start..end, &body);
    }
    source.insert_str(
        source
            .find("namespace Scintilla::Internal")
            .expect("SplitVector namespace"),
        DECLARATIONS,
    );
    source.insert_str(0, "#include <exception>\n#include <cstdint>\n");
    fs::write(output.join("SplitVector.h"), source).expect("write Rust SplitVector adapter");
}
const DECLARATIONS: &str = r#"
struct NotexSplitState {ptrdiff_t length,part,gap;size_t grow,size;};
using NotexSplitCall=bool (*)(void *,int,ptrdiff_t,ptrdiff_t,ptrdiff_t,NotexSplitState *) noexcept;
extern "C" void notex_split_gap(void *,NotexSplitCall,ptrdiff_t) noexcept;
extern "C" void notex_split_room(void *,NotexSplitCall,ptrdiff_t) noexcept;
extern "C" void notex_split_init(void *,NotexSplitCall) noexcept;
extern "C" void notex_split_reallocate(void *,NotexSplitCall,size_t) noexcept;
extern "C" ptrdiff_t notex_split_insert(void *,NotexSplitCall,ptrdiff_t,ptrdiff_t,int) noexcept;
extern "C" void notex_split_delete(void *,NotexSplitCall,ptrdiff_t,ptrdiff_t) noexcept;
extern "C" void notex_split_range(void *,NotexSplitCall,ptrdiff_t,ptrdiff_t) noexcept;
extern "C" void notex_split_buffer(void *,NotexSplitCall) noexcept;
extern "C" ptrdiff_t notex_split_pointer(void *,NotexSplitCall,ptrdiff_t,ptrdiff_t) noexcept;
extern "C" ptrdiff_t notex_split_index(ptrdiff_t,ptrdiff_t,ptrdiff_t,ptrdiff_t,bool) noexcept;
extern "C" void notex_split_ensure(void *,NotexSplitCall,ptrdiff_t) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,ptrdiff_t a,ptrdiff_t b,ptrdiff_t last,NotexSplitState *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;switch(op){
 case 0:*reply={d.lengthBody,d.part1Length,d.gapLength,d.growSize,d.body.size()};break;
 case 1:std::move_backward(d.body.data()+a,d.body.data()+b,d.body.data()+last);break;
 case 2:std::move(d.body.data()+a,d.body.data()+b,d.body.data()+last);break;
 case 3:d.part1Length=a;break;
 case 4:d.growSize=static_cast<size_t>(a);break;
 case 5:d.ReAllocate(static_cast<size_t>(a));break;
 case 6:d.GapTo(a);break;
 case 7:d.gapLength+=a;break;
 case 8:d.body.reserve(static_cast<size_t>(a));break;
 case 9:d.body.resize(static_cast<size_t>(a));break;
 case 10:d.body.clear();break;
 case 11:d.body.shrink_to_fit();break;
 case 12:d.lengthBody=0;d.part1Length=0;d.gapLength=0;d.growSize=8;break;
 case 13:d.lengthBody+=a;d.part1Length+=a;d.gapLength-=a;break;
 case 14:d.lengthBody-=a;d.gapLength+=a;break;
 case 15:d.RoomFor(a);break;
 case 16:d.Init();break;
 case 20:ELEMENT_OPERATION break;
 case 21:COPY_OPERATION break;
 case 22:{T emptyOne={};d.body[d.lengthBody]=std::move(emptyOne);break;}
 case 23:d.InsertEmpty(a,b);break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;

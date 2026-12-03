use std::{fs, path::Path};
fn replace(source: &mut String, head: &str, body: &str) {
    let start = source.find(head).expect("sparse method");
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
    source.replace_range(brace..end, &format!("{{\n{body}\n}}"));
}
pub fn generate(repository: &Path, output: &Path) {
    let original = fs::read_to_string(repository.join("scintilla/src/SparseVector.h"))
        .unwrap()
        .replace("\r\n", "\n");
    let mut source = original.clone();
    for (head, kind, position, length, returns, assertion) in [
        (
            "Sci::Position ElementFromPosition(",
            0,
            "position",
            "0",
            "return result;",
            "",
        ),
        (
            "const T& ValueAt(",
            1,
            "position",
            "0",
            "if(result>=0)return values.ValueAt(result);return empty;",
            "assert(position<=Length());",
        ),
        (
            "void InsertSpace(",
            5,
            "position",
            "insertLength",
            "",
            "assert(position<=Length());",
        ),
        (
            "void DeletePosition(",
            6,
            "position",
            "0",
            "",
            "assert(position<Length());",
        ),
        ("void DeleteAll(", 7, "0", "0", "", ""),
        ("void DeleteRange(", 8, "position", "deleteLength", "", ""),
        (
            "Sci::Position PositionNext(",
            9,
            "start",
            "0",
            "return result;",
            "",
        ),
        (
            "Sci::Position IndexAfter(",
            10,
            "position",
            "0",
            "return result;",
            "assert(position<Length());",
        ),
        ("void Check(", 11, "0", "0", "", ""),
    ] {
        let body = format!(
            "{assertion}\nNotexSparseContext context{{*const_cast<SparseVector *>(this),{{}},{position}}};const auto result=notex_sparse_vector(&context,NotexSparseNative,{kind},{position},{length});if(context.failure)std::rethrow_exception(context.failure);{returns}"
        );
        replace(&mut source, head, &body);
    }
    replace(&mut source, "T Extract(", EXTRACT);
    replace(&mut source, "void SetValueAt(", SET_VALUE);
    let at = source.find("\npublic:\n").unwrap();
    source.insert_str(at, NATIVE);
    let at = source.find("namespace Scintilla::Internal {").unwrap();
    source.insert_str(at, DECLARATIONS);
    source.insert_str(0, "#include <exception>\n#include <stdexcept>\n");
    fs::write(output.join("SparseVector.h"), source).unwrap();
    fs::write(output.join("notex_reference_sparse_vector.h"), original).unwrap();
}
const DECLARATIONS: &str = r#"
#ifndef NOTEX_SPARSE_VECTOR_ABI
#define NOTEX_SPARSE_VECTOR_ABI
using NotexSparseVectorCall=bool (*)(void *,int,ptrdiff_t,ptrdiff_t,ptrdiff_t *)noexcept;
extern "C" ptrdiff_t notex_sparse_vector(void *,NotexSparseVectorCall,int,ptrdiff_t,ptrdiff_t)noexcept;
#endif
"#;
const NATIVE: &str = r#"
 struct NotexSparseContext{SparseVector &self;std::exception_ptr failure;ptrdiff_t position=0;};
 static bool NotexSparseNative(void *opaque,int op,ptrdiff_t a,ptrdiff_t b,ptrdiff_t *reply)noexcept{
  auto &c=*static_cast<NotexSparseContext *>(opaque);if(c.failure)return false;try{auto &d=c.self;switch(op){
   case 0:*reply=d.Length();break;case 1:*reply=d.starts.Partitions();break;case 2:*reply=d.starts.PartitionFromPosition(a);break;case 3:*reply=d.starts.PositionFromPartition(a);break;
   case 4:*reply=static_cast<bool>(d.values.ValueAt(a)!=T());break;case 5:d.ClearValue(a);break;case 6:d.starts.RemovePartition(a);break;case 7:d.values.Delete(a);break;
   case 8:d.starts.InsertPartition(a,b);break;case 9:d.values.InsertEmpty(a,b);break;case 10:d.starts.InsertText(a,b);break;case 11:*reply=d.values.Length();break;case 12:d.starts.Check();break;
   case 13:if(a==1)throw std::runtime_error("SparseVector: deleting end partition.");throw std::runtime_error("SparseVector: Partitions and values different lengths.");
   case 14:
#ifdef CHECK_CORRECTNESS
    *reply=1;
#endif
    break;
   case 15:*reply=d.ElementFromPosition(a);break;case 17:d.starts=Partitioning<Sci::Position>();break;case 18:d.values=SplitVector<T>();break;
   case 24:switch(b){case 0:assert(a<=d.Length());break;case 1:assert(a>0);break;case 2:assert(c.position<=a);break;case 3:assert(a<=d.Elements());break;}break;
  }return true;}catch(...){c.failure=std::current_exception();return false;}
 }
"#;
const EXTRACT: &str = r#"
 assert(position<=Length());
 NotexSparseContext context{*this,{},position};const auto partition=notex_sparse_vector(&context,NotexSparseNative,2,position,0);if(context.failure)std::rethrow_exception(context.failure);
 assert(partition>=0);assert(partition<=starts.Partitions());assert(starts.PositionFromPartition(partition)==position);
 T value=std::move(values.operator[](partition));
 notex_sparse_vector(&context,NotexSparseNative,3,partition,0);if(context.failure)std::rethrow_exception(context.failure);return value;
"#;
const SET_VALUE: &str = r#"
 assert(position<=Length());
 struct Context{NotexSparseContext base;ParamType &value;};Context context{{*this,{},position},value};
 const auto native=+[](void *opaque,int op,ptrdiff_t a,ptrdiff_t b,ptrdiff_t *reply)noexcept{
  auto &c=*static_cast<Context *>(opaque);if(c.base.failure)return false;try{switch(op){
   case 20:*reply=static_cast<bool>(c.value==T());break;case 21:c.base.self.values.SetValueAt(a,std::forward<ParamType>(c.value));break;case 22:c.base.self.values.Insert(a,std::forward<ParamType>(c.value));break;
   default:return NotexSparseNative(&c.base,op,a,b,reply);
  }return true;}catch(...){c.base.failure=std::current_exception();return false;}
 };
 notex_sparse_vector(&context,native,4,position,0);if(context.base.failure)std::rethrow_exception(context.base.failure);
"#;

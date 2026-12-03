use std::{fs, path::Path};
pub fn generate(repository: &Path, output: &Path) {
    let mut source = fs::read_to_string(repository.join("scintilla/src/Partitioning.h"))
        .expect("original Partitioning")
        .replace("\r\n", "\n");
    for (signature, op) in [
        ("void RangeAddDelta(T start, T end, T delta) noexcept", -1),
        ("void ApplyStep(T partitionUpTo) noexcept", 0),
        ("void BackStep(T partitionDownTo) noexcept", 1),
        ("void InsertPartition(T partition, T pos)", 2),
        (
            "void InsertPartitions(T partition, const T *positions, size_t length)",
            3,
        ),
        (
            "void InsertPartitionsWithCast(T partition, const ptrdiff_t *positions, size_t length)",
            4,
        ),
        (
            "void SetPartitionStartPosition(T partition, T pos) noexcept",
            5,
        ),
        ("void InsertText(T partitionInsert, T delta) noexcept", 6),
        ("void RemovePartition(T partition)", 7),
        ("T PositionFromPartition(T partition) const noexcept", 8),
        ("T PartitionFromPosition(T pos) const noexcept", 9),
        ("void DeleteAll()", 10),
        ("void Check() const", 12),
    ] {
        let start = source
            .find(signature)
            .unwrap_or_else(|| panic!("Partitioning method {signature}"));
        let end = start + source[start..].find("\n\t}").expect("Partitioning end") + 3;
        let (a, b, count, cast) = match op {
            0 => ("partitionUpTo", "0", "0", "nullptr"),
            1 => ("partitionDownTo", "0", "0", "nullptr"),
            2 | 5 => ("partition", "pos", "0", "nullptr"),
            3 => ("partition", "0", "length", "nullptr"),
            4 => ("partition", "0", "length", "positions"),
            6 => ("partitionInsert", "delta", "0", "nullptr"),
            7 | 8 => ("partition", "0", "0", "nullptr"),
            9 => ("pos", "0", "0", "nullptr"),
            _ => ("0", "0", "0", "nullptr"),
        };
        let me = if matches!(op, 8 | 9 | 12) {
            "*const_cast<Partitioning *>(this)"
        } else {
            "*this"
        };
        let positions = if op == 3 {
            "positions,length"
        } else {
            "nullptr,0"
        };
        let invoke = if op == -1 {
            "notex_partition_range_add(&context,native,start,end,delta,sizeof(T)*8);".to_owned()
        } else {
            format!(
                "const ptrdiff_t result=notex_partition_policy(&context,native,{op},{a},{b},{count},{cast},sizeof(T)*8);"
            )
        };
        let tail = if op == 8 || op == 9 {
            "return static_cast<T>(result);"
        } else if op == 12 {
            r#"switch(result){case 1:throw std::runtime_error("Partitioning: Length can not be negative.");case 2:throw std::runtime_error("Partitioning: Must always have 1 or more partitions.");case 3:throw std::runtime_error("Partitioning: Invalid empty partitioning.");case 4:throw std::runtime_error("Partitioning: Negative partition.");case 5:throw std::runtime_error("Partitioning: Empty partition.");}"#
        } else {
            ""
        };
        let body = format!(
            "{signature} {{\n{}\nstruct Context {{Partitioning &d;const T *positions;size_t length;std::exception_ptr failure;}};\nContext context{{{me},{positions},{{}}}};\n{CALLBACK}\n{invoke}\nif(context.failure)std::rethrow_exception(context.failure);\n{tail}\n{}\n\t}}",
            if op == 12 {
                "#ifdef CHECK_CORRECTNESS"
            } else {
                ""
            },
            if op == 12 { "#endif" } else { "" }
        );
        source.replace_range(start..end, &body);
    }
    let old = "\t\tbody.Insert(0, 0);\t// This value stays 0 for ever\n\t\tbody.Insert(1, 0);\t// This is the end of the first partition and will be the start of the second";
    // Initialization is two typed native insertions; storage construction remains C++.
    assert!(
        source.contains(old),
        "Partitioning constructor shape changed"
    );
    source.insert_str(
        source
            .find("namespace Scintilla::Internal")
            .expect("Partitioning namespace"),
        DECLARATIONS,
    );
    source.insert_str(0, "#include <exception>\n");
    fs::write(output.join("Partitioning.h"), source).expect("write Rust Partitioning adapter");
}
const DECLARATIONS: &str = r#"
struct NotexPartitionReply {ptrdiff_t value,step,delta,length,gap;void *pointer;};
using NotexPartitionCall=bool (*)(void *,int,ptrdiff_t,ptrdiff_t,NotexPartitionReply *) noexcept;
extern "C" void notex_partition_range_add(void *,NotexPartitionCall,ptrdiff_t,ptrdiff_t,ptrdiff_t,int) noexcept;
extern "C" ptrdiff_t notex_partition_policy(void *,NotexPartitionCall,int,ptrdiff_t,ptrdiff_t,size_t,const ptrdiff_t *,int) noexcept;
"#;
const CALLBACK: &str = r#"
const auto native=[](void *opaque,int op,ptrdiff_t a,ptrdiff_t b,NotexPartitionReply *reply)noexcept{
 auto &c=*static_cast<Context *>(opaque);if(c.failure)return false;
 try{auto &d=c.d;switch(op){
 case 0:*reply={d.Partitions(),d.stepPartition,d.stepLength,d.body.Length(),d.body.GapPosition(),nullptr};break;
 case 1:d.RangeAddDelta(static_cast<T>(a),static_cast<T>(b),d.stepLength);break;
 case 2:d.stepPartition=static_cast<T>(a);break;
 case 3:d.stepLength=static_cast<T>(a);break;
 case 4:d.body.Insert(a,static_cast<T>(b));break;
 case 5:d.body.InsertFromArray(a,c.positions,0,c.length);break;
 case 6:reply->pointer=d.body.InsertEmpty(a,b);break;
 case 7:d.body.SetValueAt(a,static_cast<T>(b));break;
 case 8:d.ApplyStep(static_cast<T>(a));break;
 case 9:d.BackStep(static_cast<T>(a));break;
 case 10:d.body.Delete(a);break;
 case 11:reply->value=d.body.ValueAt(a);break;
 case 12:reply->value=d.body[a];break;
 case 13:d.body.DeleteAll();break;
 case 15:reply->pointer=&d.body[a];break;
 case 16:d.RangeAddDelta(static_cast<T>(a),static_cast<T>(b),-d.stepLength);break;
 case 17:reply->value=d.PositionFromPartition(static_cast<T>(a));break;
 }return true;}catch(...){c.failure=std::current_exception();return false;}
};
"#;

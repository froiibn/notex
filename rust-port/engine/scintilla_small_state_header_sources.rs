use std::{fs,path::Path};
fn between(source:&str,start:&str,end:&str)->String{let first=source.find(start).unwrap();let last=first+source[first..].find(end).unwrap();source[first..last].to_owned()}
pub fn generate(repository:&Path,output:&Path){
 let mut position=fs::read_to_string(repository.join("scintilla/src/PositionCache.h")).unwrap().replace("\r\n","\n");
 let mut history=fs::read_to_string(repository.join("scintilla/src/ChangeHistory.h")).unwrap().replace("\r\n","\n");
 let original_position=between(&position,"class Representation {","using SingleByteWidths");
 let original_edition=between(&history,"struct EditionCount {","// EditionSet");
 fs::write(output.join("notex_reference_small_position_classes.inc"),original_position.replace("class SpecialRepresentations {","struct SpecialRepresentations {")).unwrap();
 fs::write(output.join("notex_reference_small_edition_class.inc"),original_edition).unwrap();
 assert!(position.contains("return startByteHasReprs[ch] != 0;"));
 position=position.replace("return startByteHasReprs[ch] != 0;","return notex_special_representation_may_contain(startByteHasReprs[ch]);");
 assert!(position.contains("return start + length;"));position=position.replace("return start + length;","return notex_text_segment_end(start,length);");
 assert!(history.contains("return (edition == other.edition) && (count == other.count);"));
 history=history.replace("return (edition == other.edition) && (count == other.count);","if(!__builtin_is_constant_evaluated())return notex_edition_count_equal(edition,count,other.edition,other.count);\nreturn (edition == other.edition) && (count == other.count);");
 let abi="#ifndef NOTEX_SMALL_STATE_HEADER_ABI\n#define NOTEX_SMALL_STATE_HEADER_ABI\nextern \"C\" bool notex_special_representation_may_contain(unsigned short)noexcept;\nextern \"C\" int notex_text_segment_end(int,int)noexcept;\nextern \"C\" bool notex_edition_count_equal(int,int,int,int)noexcept;\n#endif\n";
 fs::write(output.join("notex_small_state_header_abi.h"),abi).unwrap();
 fs::write(output.join("notex_small_position_classes.inc"),between(&position,"class Representation {","using SingleByteWidths").replace("class SpecialRepresentations {","struct SpecialRepresentations {")).unwrap();
 fs::write(output.join("notex_small_edition_class.inc"),between(&history,"struct EditionCount {","// EditionSet")).unwrap();
 position.insert_str(0,"#include \"notex_small_state_header_abi.h\"\n");history.insert_str(0,"#include \"notex_small_state_header_abi.h\"\n");
 fs::write(output.join("PositionCache.h"),position).unwrap();fs::write(output.join("ChangeHistory.h"),history).unwrap();
}

use std::{fs,path::Path};
pub fn postprocess(path:&Path,manifest:&Path,output:&Path){
 let mut source=fs::read_to_string(path).unwrap().replace("\r\n","\n");let first=source.find("ViewStyle::ViewStyle(size_t stylesSize_)").unwrap();let end=first+source[first..].find("\n}\n").unwrap()+2;
 let fingerprint=source[first..end].bytes().fold(0xcbf29ce484222325u64,|h,b|(h^u64::from(b)).wrapping_mul(0x100000001b3));assert_eq!(fingerprint,0x3e08d905fc7f6007u64,"review changed ViewStyle constructor");
 fs::write(output.join("notex_reference_view_constructor.inc"),&source[first..end]).unwrap();
 let header=manifest.join("engine/view_constructor_ffi.h");let bridge=manifest.join("engine/view_constructor_callback.inc");for file in [&header,&bridge]{println!("cargo:rerun-if-changed={}",file.display());}fs::copy(header,output.join("view_constructor_ffi.h")).unwrap();fs::copy(bridge,output.join("notex_view_constructor_callback.inc")).unwrap();
 let body="ViewStyle::ViewStyle(size_t stylesSize_):styles(stylesSize_),markers(notex_view_constructor_size(0)),indicators(notex_view_constructor_size(1)),ms(notex_view_constructor_size(2)){\n#include \"notex_view_constructor_callback.inc\"\n}";
 source.replace_range(first..end,body);fs::write(output.join("notex_view_constructor.inc"),body).unwrap();source.insert_str(0,"#include <exception>\n#include \"view_constructor_ffi.h\"\n");fs::write(path,source).unwrap();
 // Constructor-only fixtures use pristine class declarations and typed SDK stubs.
 let helpers=manifest.join("engine/view_constructor_fixture_helpers.inc");
 let compare=manifest.join("engine/view_constructor_compare_fields.inc");
 let fixture=manifest.join("tests/view_style_fixture.inc");
 for file in [&helpers,&compare,&fixture]{println!("cargo:rerun-if-changed={}",file.display());}
 let helper=fs::read_to_string(helpers).unwrap();let split=helper.find("void ViewStyle::Initialize()").unwrap();
 fs::write(output.join("notex_view_constructor_fixture_helpers.inc"),&helper[..split]).unwrap();
 fs::write(output.join("notex_reference_view_constructor_initialize.inc"),&helper[split..]).unwrap();
 fs::copy(compare,output.join("notex_view_constructor_compare_fields.inc")).unwrap();
 let classes=fs::read_to_string(output.join("notex_view_style_fixture_classes.inc")).unwrap();
 assert!(classes.contains("explicit ViewStyle(size_t stylesSize_=basicStyleSize);"));
 fs::write(output.join("notex_view_constructor_fixture_classes.inc"),classes.replace("explicit ViewStyle(size_t stylesSize_=basicStyleSize);","explicit ViewStyle(size_t stylesSize_=basicStyleSize);\n void Initialize();")).unwrap();
 let base=fs::read_to_string(fixture).unwrap().replace("notex_view_style_fixture_classes.inc","notex_view_constructor_fixture_classes.inc")
 .replace("return ColourRGBA(0x11,0x22,0x33);","SdkTouch(1);return ColourRGBA(theme,0x22,0x33);")
 .replace("return ColourRGBA(0x88,0x99,0xAA);","SdkTouch(2);return ColourRGBA(0x88,theme,0xAA);")
 .replace("return \"mock font\";","SdkTouch(3);return \"mock font\";");
 fs::write(output.join("notex_view_constructor_fixture_base.inc"),base).unwrap();
 let callback=fs::read_to_string(manifest.join("engine/view_constructor_callback.inc")).unwrap();
 fs::write(output.join("notex_view_constructor_fixture_callback.inc"),callback.replace("switch(op){","if(op<89)StatementTouch(op);switch(op){")).unwrap();

}

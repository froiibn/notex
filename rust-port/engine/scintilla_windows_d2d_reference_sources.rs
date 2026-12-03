//! Independent pristine TU for real Direct2D SDK differential tests.
use std::{fs,path::{Path,PathBuf}};
pub fn prepare(repository:&Path,output:&Path)->PathBuf{
 let path=repository.join("scintilla/win32/SurfaceD2D.cxx");println!("cargo:rerun-if-changed={}",path.display());let original=fs::read_to_string(path).unwrap().replace("\r\n","\n");
 let source=decorate(&original,"Original",Some(&repository.join("scintilla/win32/PlatWin.h")));
 let generated=output.join("notex_reference_surface_d2d.cxx");fs::write(&generated,source).unwrap();generated
}
pub fn decorate(source:&str,prefix:&str,original_header:Option<&Path>)->String{
 let mut source=source.replace("Font::Allocate(",&format!("NotexD2D{prefix}Font(")).replace("Surface::Allocate(",&format!("NotexD2D{prefix}Factory("));
 if let Some(header)=original_header{source=source.replace("#include \"PlatWin.h\"",&format!("#include \"{}\"",header.to_string_lossy().replace('\\',"/")));}
 let mut head=String::new();for name in["LoadD2D","ReleaseD2D","CreateD3D","CreateDCRenderTarget","BrushSolidCreate","GeometryCreate","GeometrySinkCreate","StrokeStyleCreate","LayoutCreate","pIDWriteFactory","pD2DFactory"]{head.push_str(&format!("#define {name} NotexD2D{prefix}{name}\n"));}format!("{head}{source}")
}

use std::{fs,path::Path};
fn replace(source:&mut String,signature:&str,changed:&str)->String{let start=source.find(signature).expect("original D2D inline COM policy");let brace=start+source[start..].find('{').unwrap();let mut depth=0;let mut end=0;for(offset,byte)in source.as_bytes()[brace..].iter().enumerate(){match byte{b'{'=>depth+=1,b'}'=>{depth-=1;if depth==0{end=brace+offset+1;break;}},_=>{}}}assert!(end>brace);let original=source[start..end].to_owned();source.replace_range(start..end,changed);original}
pub fn postprocess(generated:&Path,_manifest:&Path,output:&Path){
 let mut source=fs::read_to_string(generated).unwrap().replace("\r\n","\n");let start=source.find("class BlobInline final").unwrap();let end=start+source[start..].find("\n};").unwrap()+3;let class=source[start..end].to_owned();fs::write(output.join("notex_reference_windows_d2d_blob_class.inc"),class).unwrap();let mut reference=String::new();let mut methods=String::new();
 for(signature,body)in[
  ("STDMETHODIMP BlobInline::QueryInterface(",r#"struct Context{BlobInline*self;const IID&iid;void**out;}context{this,riid,ppv};const auto call=[](void*p,unsigned operation,ptrdiff_t*out)noexcept{auto&s=*static_cast<Context*>(p);switch(operation){case 0:*out=s.out!=nullptr;break;case 1:*s.out=nullptr;break;case 2:*out=s.iid==IID_IUnknown;break;case 3:*s.out=s.self;break;case 4:*out=s.iid==__uuidof(IDWriteInlineObject);break;case 5:*out=*s.out!=nullptr;break;}return true;};return static_cast<HRESULT>(notex_windows_d2d_blob_query(&context,call));"#),
  ("STDMETHODIMP_(ULONG) BlobInline::AddRef()","return notex_windows_d2d_blob_fixed(1);"),
  ("STDMETHODIMP_(ULONG) BlobInline::Release()","return notex_windows_d2d_blob_fixed(1);"),
  ("COM_DECLSPEC_NOTHROW HRESULT STDMETHODCALLTYPE BlobInline::Draw(","return static_cast<HRESULT>(notex_windows_d2d_blob_fixed(0));"),
  ("COM_DECLSPEC_NOTHROW HRESULT STDMETHODCALLTYPE BlobInline::GetMetrics(","return static_cast<HRESULT>(notex_windows_d2d_blob_metrics(width,metrics));"),
  ("COM_DECLSPEC_NOTHROW HRESULT STDMETHODCALLTYPE BlobInline::GetOverhangMetrics(","return static_cast<HRESULT>(notex_windows_d2d_blob_overhang(reinterpret_cast<float*>(overhangs)));"),
  ("COM_DECLSPEC_NOTHROW HRESULT STDMETHODCALLTYPE BlobInline::GetBreakConditions(","return static_cast<HRESULT>(notex_windows_d2d_blob_break(reinterpret_cast<int*>(breakConditionBefore),reinterpret_cast<int*>(breakConditionAfter)));"),
 ]{let start=source.find(signature).unwrap();let brace=start+source[start..].find('{').unwrap();let changed=format!("{}\n{body}\n}}\n",&source[start..brace+1]);reference.push_str(&replace(&mut source,signature,&changed));reference.push('\n');methods.push_str(&changed);}
 fs::write(output.join("notex_reference_windows_d2d_blob.inc"),reference).unwrap();fs::write(output.join("notex_windows_d2d_blob_methods.inc"),methods).unwrap();let at=source.find("class BlobInline final").unwrap();let ffi=r#"static_assert(sizeof(DWRITE_INLINE_OBJECT_METRICS)==16&&sizeof(DWRITE_OVERHANG_METRICS)==16&&sizeof(DWRITE_BREAK_CONDITION)==4&&DWRITE_BREAK_CONDITION_NEUTRAL==0);
extern "C"{
int notex_windows_d2d_blob_query(void*,bool(*)(void*,unsigned,ptrdiff_t*)noexcept)noexcept;
int notex_windows_d2d_blob_metrics(double,void*)noexcept;
int notex_windows_d2d_blob_overhang(float*)noexcept;
int notex_windows_d2d_blob_break(int*,int*)noexcept;
unsigned notex_windows_d2d_blob_fixed(unsigned)noexcept;
}
"#;source.insert_str(at,ffi);fs::write(output.join("notex_windows_d2d_blob_ffi.inc"),ffi).unwrap();fs::write(generated,source).unwrap();
}

use std::{fs, path::Path};
pub fn postprocess(path: &Path, output: &Path) {
    let mut source = fs::read_to_string(path).unwrap();
    replace(&mut source, output);
    fs::write(path, source).unwrap();
}
pub fn replace(source: &mut String, output: &Path) {
    let signature =
        "bool BoundsContains(PRectangle rcBounds, HRGN hRgnBounds, PRectangle rcCheck) noexcept";
    let first = source.find(signature).unwrap();
    let last = first + source[first..].find("\n}\n").unwrap() + 2;
    fs::write(
        output.join("notex_reference_windows_bounds.inc"),
        &source[first..last],
    )
    .unwrap();
    source.replace_range(first..last, REPLACEMENT);
    fs::write(output.join("notex_windows_bounds_adapter.inc"), REPLACEMENT).unwrap();
}
const REPLACEMENT: &str = r#"
using NotexWindowsBoundsCall=int (*)(void *,int)noexcept;
extern "C" bool notex_windows_bounds(void *,NotexWindowsBoundsCall)noexcept;
static_assert(NULLREGION==1&&RGN_DIFF==4);
bool BoundsContains(PRectangle rcBounds,HRGN hRgnBounds,PRectangle rcCheck)noexcept{
 struct Context{PRectangle bounds,check;HRGN region,test,difference;};Context context{rcBounds,rcCheck,hRgnBounds,{},{}};
 const auto native=+[](void *opaque,int op)noexcept{
  auto &c=*static_cast<Context *>(opaque);switch(op){
   case 0:return int(c.check.Empty());case 1:return int(c.bounds.Contains(c.check));case 2:return int(c.region!=nullptr);
   case 3:{const RECT rectangle=RectFromPRectangle(c.check);c.test=::CreateRectRgnIndirect(&rectangle);return int(c.test!=nullptr);}
   case 4:c.difference=::CreateRectRgn(0,0,0,0);return int(c.difference!=nullptr);
   case 5:return ::CombineRgn(c.difference,c.test,c.region,RGN_DIFF);
   case 6: ::DeleteRgn(c.difference);break;case 7: ::DeleteRgn(c.test);break;
  }return 0;
 };
 return notex_windows_bounds(&context,native);
}
"#;

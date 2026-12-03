struct Context{WNDCLASSEX description{};}context;
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t,NotexListLifecycleFrame*,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);switch(op){
case 110:c.description.cbSize=sizeof(c.description);c.description.style=CS_GLOBALCLASS|CS_HREDRAW|CS_VREDRAW;c.description.cbWndExtra=sizeof(ListBoxX*);c.description.hInstance=hinstPlatformRes;c.description.lpfnWndProc=ListBoxX::StaticWndProc;break;
case 111:c.description.hCursor=LoadCursor({},IDC_ARROW);c.description.lpszClassName=ListBoxX_ClassName;break;
case 112:*out=RegisterClassEx(&c.description);break;
case 113:*out=hinstPlatformRes!=nullptr;break;
case 114:UnregisterClass(ListBoxX_ClassName,hinstPlatformRes);break;
default:return false;}return true;};
NotexListLifecycleFrame frame{};

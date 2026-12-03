 struct Context{TextPositions&poses;const TextWide&wide;IDWriteTextFormat*format;TextLayout layout;std::optional<VarBuffer<DWRITE_CLUSTER_METRICS,stackBufferLength>>clusters;UINT32 count=0;std::exception_ptr failure;}context{poses,tbuf,pTextFormat};
 const auto callback=+[](void*opaque,unsigned operation,NotexD2DTextValue*value)noexcept{
  auto&state=*static_cast<Context*>(opaque);auto&v=*value;
  try{switch(operation){
   case 0:v.a=state.format!=nullptr;break;case 1:v.a=state.wide.tlen;break;case 2:v.a=reinterpret_cast<ptrdiff_t>(state.poses.buffer);break;case 3:state.layout=LayoutCreate(state.wide.AsView(),state.format);break;case 4:v.a=static_cast<bool>(state.layout);break;case 5:state.clusters.emplace(state.wide.tlen);break;case 6:v.a=state.layout->GetClusterMetrics(state.clusters->buffer,state.wide.tlen,&state.count);break;case 7:v.a=state.count;break;case 8:v.x=state.clusters->buffer[v.a].width;v.a=state.clusters->buffer[v.a].length;break;case 9:PLATFORM_ASSERT(v.a==state.wide.tlen);break;
  }return true;}catch(...){state.failure=std::current_exception();return false;}
 };
 const auto result=notex_windows_d2d_clusters(&context,callback);if(context.failure)std::rethrow_exception(context.failure);return static_cast<HRESULT>(result);

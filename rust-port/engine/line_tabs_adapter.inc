namespace {
using NotexTabCallback=bool(*)(void*,unsigned int,ptrdiff_t,ptrdiff_t,ptrdiff_t*) noexcept;
extern "C" ptrdiff_t notex_line_tabs(void*,NotexTabCallback,unsigned int,ptrdiff_t,ptrdiff_t) noexcept;
template<class Storage>
ptrdiff_t RunNotexLineTabs(Storage &storage,unsigned int kind,ptrdiff_t line,ptrdiff_t value=0){
	struct Context{Storage &storage;ptrdiff_t value;std::exception_ptr error;}context{storage,value,{}};
	const auto native=+[](void *opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,ptrdiff_t *result) noexcept{
		auto &context=*static_cast<Context*>(opaque);auto &storage=context.storage;
		try{
			switch(op){
			case 0:*result=storage.Length();return true;
			case 4:*result=storage[a]!=nullptr;return true;
			case 8:*result=storage[a]->size();return true;
			case 9:*result=(*storage[a])[static_cast<size_t>(b)];return true;
			}
			if constexpr(!std::is_const_v<Storage>){
				switch(op){
				case 1:storage.EnsureLength(a);break;
				case 2:storage.Insert(a,nullptr);break;
				case 3:storage.InsertEmpty(a,b);break;
				case 5:storage[a].reset();break;
				case 6:storage.Delete(a);break;
				case 7:storage[a]->clear();break;
				case 10:storage[a]=std::make_unique<TabstopList>();break;
				case 11:storage[a]->insert(storage[a]->begin()+b,static_cast<int>(context.value));break;
				case 12:storage.DeleteAll();break;
				case 13:throw std::length_error("tab stop line capacity");
				default:return false;
				}
				*result=0;return true;
			}
			return false;
		}catch(...){context.error=std::current_exception();return false;}
	};
	const auto result=notex_line_tabs(&context,native,kind,line,value);
	if(context.error)std::rethrow_exception(context.error);
	return result;
}
}
void LineTabstops::Init(){RunNotexLineTabs(tabstops,0,0);}
void LineTabstops::InsertLine(Sci::Line line){RunNotexLineTabs(tabstops,1,line);}
void LineTabstops::InsertLines(Sci::Line line,Sci::Line count){RunNotexLineTabs(tabstops,2,line,count);}
void LineTabstops::RemoveLine(Sci::Line line){RunNotexLineTabs(tabstops,3,line);}
bool LineTabstops::ClearTabstops(Sci::Line line)noexcept{return RunNotexLineTabs(tabstops,4,line)!=0;}
bool LineTabstops::AddTabstop(Sci::Line line,int value){return RunNotexLineTabs(tabstops,5,line,value)!=0;}
int LineTabstops::GetNextTabstop(Sci::Line line,int value)const noexcept{return static_cast<int>(RunNotexLineTabs(tabstops,6,line,value));}

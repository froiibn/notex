namespace {
struct NotexBreakSegment {int start,length;const void *representation;};
struct NotexBreakInsertion {ptrdiff_t position;int operation;};
using NotexBreakCallback=bool (*)(void *,unsigned int,ptrdiff_t,ptrdiff_t,ptrdiff_t *) noexcept;
extern "C" {
NotexBreakInsertion notex_break_insertion(const int *,size_t,int,ptrdiff_t) noexcept;
bool notex_break_more(int,int,ptrdiff_t) noexcept;
NotexBreakSegment notex_break_next(void *,NotexBreakCallback,unsigned int) noexcept;
}
template<class Function>
NotexBreakSegment RunNotexBreak(Function &function,unsigned int kind){
	struct Context{Function &function;std::exception_ptr error;}context{function,{}};
	const auto callback=+[](void *opaque,unsigned int op,ptrdiff_t first,ptrdiff_t second,ptrdiff_t *result) noexcept {
		auto &context=*static_cast<Context *>(opaque);try{*result=context.function(op,first,second);return true;}catch(...){context.error=std::current_exception();return false;}
	};
	const auto result=notex_break_next(&context,callback,kind);if(context.error)std::rethrow_exception(context.error);return result;
}
}
void BreakFinder::Insert(Sci::Position value){
	const auto insertion=notex_break_insertion(selAndEdge.data(),selAndEdge.size(),nextBreak,value);
	switch(insertion.operation){case 1:selAndEdge.push_back(static_cast<int>(value));break;case 2:selAndEdge.insert(selAndEdge.begin()+insertion.position,1,static_cast<int>(value));break;}
}
TextSegment BreakFinder::Next(){
	static_assert(static_cast<int>(EncodingFamily::eightBit)==0&&static_cast<int>(EncodingFamily::unicode)==1&&lengthEachSubdivision==100&&lengthStartSubdivision==300);
	const char *characters=nullptr;
	auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t second)->ptrdiff_t{
		switch(op){
		case 0:return subBreak;case 1:return nextBreak;case 2:return lineRange.Last();
		case 3:characters=&ll->chars[nextBreak];return static_cast<unsigned char>(characters[0]);
		case 4:return static_cast<int>(encodingFamily);
		case 5:return UTF8DrawBytes(characters,lineRange.Last()-nextBreak);
		case 6:return pdoc->DBCSDrawBytes(std::string_view(characters,lineRange.Last()-nextBreak));
		case 7:return ll->styles[first];
		case 8:return preprs->MayContain(static_cast<unsigned char>(first));
		case 9:return preprs->ContainsCrLf();
		case 10:return reinterpret_cast<ptrdiff_t>(preprs->GetRepresentation(std::string_view(characters,first)));
		case 11:return saeNext;case 12:return saeCurrentPos;
		case 13:saeCurrentPos=static_cast<unsigned int>(first);break;
		case 14:return selAndEdge.size();case 15:return selAndEdge[first];
		case 16:saeNext=static_cast<int>(first);break;case 17:nextBreak=static_cast<int>(first);break;case 18:subBreak=static_cast<int>(first);break;
		case 19:return pdoc->SafeSegment(std::string_view(&ll->chars[first],second));
		case 21:return static_cast<unsigned char>(characters[first]);
		}return 0;
	};
	const auto result=RunNotexBreak(native,0);return TextSegment(result.start,result.length,static_cast<const Representation *>(result.representation));
}
bool BreakFinder::More()const noexcept{return notex_break_more(subBreak,nextBreak,lineRange.Last());}
bool BreakFinder::SetNextSingleByteWidth(const SingleByteWidths &singles)noexcept{
	auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t{
		switch(op){
		case 0:return subBreak;case 1:return nextBreak;
		case 17:nextBreak=static_cast<int>(first);break;
		case 40:{const float width=singles[static_cast<unsigned char>(ll->chars[nextBreak])];unsigned int bits;std::memcpy(&bits,&width,4);return bits;}
		case 41:{const unsigned int bits=static_cast<unsigned int>(first);float width;std::memcpy(&width,&bits,4);ll->SetValue(nextBreak,width);break;}
		}return 0;
	};return RunNotexBreak(native,1).start!=0;
}

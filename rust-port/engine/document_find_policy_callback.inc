static_assert(static_cast<int>(FindOption::MatchCase)==4&&static_cast<int>(FindOption::WholeWord)==2&&static_cast<int>(FindOption::WordStart)==0x100000&&static_cast<int>(FindOption::RegExp)==0x200000&&UTF8MaxBytes==4);

struct Context{Document&document;const char*search;FindOption flags;Sci::Position*length;std::exception_ptr failure;std::vector<char>folded;CaseFolder*folder;}context{*this,search,flags,length,{},{},nullptr};
const auto callback=+[](void*opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,NotexDocumentFindFrame*frame,ptrdiff_t*out)noexcept{auto&c=*static_cast<Context*>(opaque);auto&d=c.document;try{switch(op){
case 0:*out=*c.length;break;
case 1:*out=static_cast<bool>(d.regex);break;
case 2:d.regex=std::unique_ptr<RegexSearchBase>(CreateRegexSearch(&d.charClass));break;
case 3:*out=d.regex->FindText(&d,a,b,c.search,frame->caseSensitive,frame->word,frame->wordStart,c.flags,c.length);break;
case 4:*out=d.MovePositionOutsideChar(a,b,false);break;
case 5:*out=d.NextPosition(a,static_cast<int>(b));break;
case 6:{const SplitView view=d.cb.AllView();frame->left=reinterpret_cast<const unsigned char*>(view.segment1);frame->leftLength=view.length1;frame->right=reinterpret_cast<const unsigned char*>(view.segment2);frame->total=view.length;break;}
case 7:*out=d.dbcsCodePage;break;
case 8:c.folded.resize(static_cast<size_t>(a));frame->folded=reinterpret_cast<unsigned char*>(c.folded.data());frame->foldedLength=c.folded.size();break;
case 9:*out=d.pcf->Fold(c.folded.data(),c.folded.size(),c.search,static_cast<size_t>(a));break;
case 10:*c.length=a;break;
case 11:c.folder=d.pcf.get();break;
case 12:*out=d.MatchesWordOptions(frame->word,frame->wordStart,a,b);break;
default:return false;}return true;}catch(...){c.failure=std::current_exception();return false;}};
const auto fold=+[](void*opaque,unsigned char*output,size_t capacity,const unsigned char*input,size_t length)noexcept->size_t{auto&c=*static_cast<Context*>(opaque);try{return c.folder->Fold(reinterpret_cast<char*>(output),capacity,reinterpret_cast<const char*>(input),length);}catch(...){c.failure=std::current_exception();return static_cast<size_t>(-1);}};

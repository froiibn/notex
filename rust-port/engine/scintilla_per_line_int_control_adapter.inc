struct NotexPerLineIntRequest{ptrdiff_t line,lines,sizeNew,storageLength;int argument,value,result;ptrdiff_t index,count;};
extern "C" int notex_per_line_int_next(int,size_t*,NotexPerLineIntRequest*)noexcept;
template<class Call>static void NotexPerLineIntRun(int method,Call call,NotexPerLineIntRequest&r){size_t phase=0;int op;while((op=notex_per_line_int_next(method,&phase,&r))>=0)call(op);}
#define NOTEX_PER_LINE_INT_CONTEXT(CLASS,FIELD,EXPAND) \
 auto&d=const_cast<CLASS&>(*this); \
 const auto call=[&](int op){switch(op){case 0:r.storageLength=d.FIELD.Length();break;case 1:r.value=d.FIELD[r.index];break;case 2:d.FIELD.Insert(r.line,r.value);break;case 3:d.FIELD.InsertValue(r.line,r.count,r.value);break;case 4:d.FIELD.EnsureLength(r.count);break;case 5:d.FIELD.Delete(r.line);break;case 6:d.FIELD[r.line]=r.argument;break;case 7:EXPAND;break;}};
void LineLevels::InsertLine(Sci::Line line){NotexPerLineIntRequest r{};r.line=line;NOTEX_PER_LINE_INT_CONTEXT(LineLevels,levels,d.ExpandLevels(r.count)) NotexPerLineIntRun(0,call,r);}
void LineLevels::InsertLines(Sci::Line line,Sci::Line lines){NotexPerLineIntRequest r{};r.line=line;r.lines=lines;NOTEX_PER_LINE_INT_CONTEXT(LineLevels,levels,d.ExpandLevels(r.count)) NotexPerLineIntRun(1,call,r);}
void LineLevels::ExpandLevels(Sci::Line sizeNew){NotexPerLineIntRequest r{};r.sizeNew=sizeNew;NOTEX_PER_LINE_INT_CONTEXT(LineLevels,levels,d.ExpandLevels(r.count)) NotexPerLineIntRun(2,call,r);}
int LineLevels::SetLevel(Sci::Line line,int value,Sci::Line lines){NotexPerLineIntRequest r{};r.line=line;r.lines=lines;r.argument=value;NOTEX_PER_LINE_INT_CONTEXT(LineLevels,levels,d.ExpandLevels(r.count)) NotexPerLineIntRun(3,call,r);return r.result;}
int LineLevels::GetLevel(Sci::Line line)const noexcept{NotexPerLineIntRequest r{};r.line=line;NOTEX_PER_LINE_INT_CONTEXT(LineLevels,levels,d.ExpandLevels(r.count)) NotexPerLineIntRun(4,call,r);return r.result;}
Scintilla::FoldLevel LineLevels::GetFoldLevel(Sci::Line line)const noexcept{NotexPerLineIntRequest r{};r.line=line;NOTEX_PER_LINE_INT_CONTEXT(LineLevels,levels,d.ExpandLevels(r.count)) NotexPerLineIntRun(4,call,r);return static_cast<Scintilla::FoldLevel>(r.result);}
void LineState::InsertLine(Sci::Line line){NotexPerLineIntRequest r{};r.line=line;NOTEX_PER_LINE_INT_CONTEXT(LineState,lineStates,(void)d) NotexPerLineIntRun(5,call,r);}
void LineState::InsertLines(Sci::Line line,Sci::Line lines){NotexPerLineIntRequest r{};r.line=line;r.lines=lines;NOTEX_PER_LINE_INT_CONTEXT(LineState,lineStates,(void)d) NotexPerLineIntRun(6,call,r);}
void LineState::RemoveLine(Sci::Line line){NotexPerLineIntRequest r{};r.line=line;NOTEX_PER_LINE_INT_CONTEXT(LineState,lineStates,(void)d) NotexPerLineIntRun(7,call,r);}
int LineState::SetLineState(Sci::Line line,int value,Sci::Line lines){NotexPerLineIntRequest r{};r.line=line;r.lines=lines;r.argument=value;NOTEX_PER_LINE_INT_CONTEXT(LineState,lineStates,(void)d) NotexPerLineIntRun(8,call,r);return r.result;}
int LineState::GetLineState(Sci::Line line){NotexPerLineIntRequest r{};r.line=line;NOTEX_PER_LINE_INT_CONTEXT(LineState,lineStates,(void)d) NotexPerLineIntRun(9,call,r);return r.result;}
#undef NOTEX_PER_LINE_INT_CONTEXT

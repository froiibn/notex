struct NotexAnnotationReadResult{int value;const void*pointer;};
extern "C" bool notex_line_annotation_empty(ptrdiff_t)noexcept;
extern "C" NotexAnnotationReadResult notex_line_annotation_read(const void*,ptrdiff_t,ptrdiff_t,int,const unsigned char*(*)(const void*,ptrdiff_t)noexcept)noexcept;
#define NOTEX_ANNOTATION_READ(QUERY) \
 const auto read=[](const void*opaque,ptrdiff_t line)noexcept->const unsigned char*{const auto&d=*static_cast<const LineAnnotation*>(opaque);return reinterpret_cast<const unsigned char*>(d.annotations[line].get());}; \
 const auto result=notex_line_annotation_read(this,annotations.Length(),line,QUERY,read);
bool LineAnnotation::Empty()const noexcept{return notex_line_annotation_empty(annotations.Length());}
bool LineAnnotation::MultipleStyles(Sci::Line line)const noexcept{NOTEX_ANNOTATION_READ(0) return result.value;}
int LineAnnotation::Style(Sci::Line line)const noexcept{NOTEX_ANNOTATION_READ(1) return result.value;}
const char*LineAnnotation::Text(Sci::Line line)const noexcept{NOTEX_ANNOTATION_READ(2) return static_cast<const char*>(result.pointer);}
const unsigned char*LineAnnotation::Styles(Sci::Line line)const noexcept{NOTEX_ANNOTATION_READ(3) return static_cast<const unsigned char*>(result.pointer);}
int LineAnnotation::Length(Sci::Line line)const noexcept{NOTEX_ANNOTATION_READ(4) return result.value;}
int LineAnnotation::Lines(Sci::Line line)const noexcept{NOTEX_ANNOTATION_READ(5) return result.value;}
#undef NOTEX_ANNOTATION_READ
struct NotexPerLineAnnotationRequest{ptrdiff_t line,lines,length,index,count;};
extern "C" int notex_per_line_annotation_next(int,size_t*,NotexPerLineAnnotationRequest*)noexcept;
#define NOTEX_PER_LINE_ANNOTATION_CONTEXT \
 const auto call=[&](int op){switch(op){case 0:r.length=annotations.Length();break;case 1:annotations.EnsureLength(r.count);break;case 2:annotations.Insert(r.line,std::unique_ptr<char[]>());break;case 3:annotations.InsertEmpty(r.line,r.lines);break;case 4:annotations[r.index].reset();break;case 5:annotations.Delete(r.index);break;}}; \
 size_t phase=0;int op;
void LineAnnotation::InsertLine(Sci::Line line){NotexPerLineAnnotationRequest r{};r.line=line;NOTEX_PER_LINE_ANNOTATION_CONTEXT while((op=notex_per_line_annotation_next(0,&phase,&r))>=0)call(op);}
void LineAnnotation::InsertLines(Sci::Line line,Sci::Line lines){NotexPerLineAnnotationRequest r{};r.line=line;r.lines=lines;NOTEX_PER_LINE_ANNOTATION_CONTEXT while((op=notex_per_line_annotation_next(1,&phase,&r))>=0)call(op);}
void LineAnnotation::RemoveLine(Sci::Line line){NotexPerLineAnnotationRequest r{};r.line=line;NOTEX_PER_LINE_ANNOTATION_CONTEXT while((op=notex_per_line_annotation_next(2,&phase,&r))>=0)call(op);}
#undef NOTEX_PER_LINE_ANNOTATION_CONTEXT

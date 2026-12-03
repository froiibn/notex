using Scintilla::TypeProperty;
using Scintilla::LineEndType;
struct LexState;
struct FakeLexer {
	LexState &host;
	int WordListSet(int,const char *);int PropertySet(const char *,const char *);
	const char *DescribeWordListSets();int GetIdentifier();const char *GetName();void *PrivateCall(int,void *);
	const char *PropertyNames();int PropertyType(const char *);const char *DescribeProperty(const char *);const char *PropertyGet(const char *);
	int LineEndTypesSupported();int AllocateSubStyles(int,int);int SubStylesStart(int);int SubStylesLength(int);int StyleFromSubStyle(int);int PrimaryStyleFromStyle(int);
	void FreeSubStyles();void SetIdentifiers(int,const char *);int DistanceToSecondaryStyles();const char *GetSubStyleBases();int NamedStyles();const char *NameOfStyle(int);const char *TagsOfStyle(int);const char *DescriptionOfStyle(int);
};
struct LexDocument {LexState &host;void ModifiedAt(ptrdiff_t);};
struct LexState {
	LexInput state;FakeLexer lexer;FakeLexer *instance;LexDocument document;LexDocument *pdoc;int steps=0;std::vector<LexEvent> events;
	explicit LexState(LexInput input):state(input),lexer{*this},instance(input.present?&lexer:nullptr),document{*this},pdoc(&document){}
	int Action(int op,ptrdiff_t a=0,ptrdiff_t b=0,std::string text={}){events.push_back({op,a,b,std::move(text)});if(steps++==state.failure)throw std::runtime_error("lexer instance exception");if(state.detach)instance=nullptr;return state.value;}
	const char *Text(){static constexpr const char *values[]{nullptr,""," -123suffix","2147483647","nonnumeric","-0"};return values[state.text];}
#include "lex_state_declarations.inc"
};
void LexDocument::ModifiedAt(ptrdiff_t position){host.Action(100,position);}
int FakeLexer::WordListSet(int index,const char *text){return host.Action(0,index,0,text);}
int FakeLexer::PropertySet(const char *key,const char *value){return host.Action(1,0,0,std::string(key)+":"+value);}
const char *FakeLexer::DescribeWordListSets(){host.Action(2);return host.Text();}
int FakeLexer::GetIdentifier(){return host.Action(3);}
const char *FakeLexer::GetName(){host.Action(4);return host.Text();}
void *FakeLexer::PrivateCall(int operation,void *pointer){host.Action(5,operation,reinterpret_cast<ptrdiff_t>(pointer));return reinterpret_cast<void *>(uintptr_t(89));}
const char *FakeLexer::PropertyNames(){host.Action(6);return host.Text();}
int FakeLexer::PropertyType(const char *name){return host.Action(7,0,0,name);}
const char *FakeLexer::DescribeProperty(const char *name){host.Action(8,0,0,name);return host.Text();}
const char *FakeLexer::PropertyGet(const char *key){host.Action(9,0,0,key);return host.Text();}
int FakeLexer::LineEndTypesSupported(){return host.Action(10);}
int FakeLexer::AllocateSubStyles(int style,int length){return host.Action(11,style,length);}
int FakeLexer::SubStylesStart(int style){return host.Action(12,style);}
int FakeLexer::SubStylesLength(int style){return host.Action(13,style);}
int FakeLexer::StyleFromSubStyle(int style){return host.Action(14,style);}
int FakeLexer::PrimaryStyleFromStyle(int style){return host.Action(15,style);}
void FakeLexer::FreeSubStyles(){host.Action(16);}
void FakeLexer::SetIdentifiers(int style,const char *text){host.Action(17,style,0,text);}
int FakeLexer::DistanceToSecondaryStyles(){return host.Action(18);}
const char *FakeLexer::GetSubStyleBases(){host.Action(19);return host.Text();}
int FakeLexer::NamedStyles(){return host.Action(20);}
const char *FakeLexer::NameOfStyle(int style){host.Action(21,style);return host.Text();}
const char *FakeLexer::TagsOfStyle(int style){host.Action(22,style);return host.Text();}
const char *FakeLexer::DescriptionOfStyle(int style){host.Action(23,style);return host.Text();}

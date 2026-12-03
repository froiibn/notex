namespace {
using NotexLexStateCallback=bool (*)(void *,unsigned int,ptrdiff_t,ptrdiff_t,ptrdiff_t *) noexcept;
extern "C" ptrdiff_t notex_lex_state_policy(void *,NotexLexStateCallback,unsigned int,ptrdiff_t) noexcept;
template<class Function>
ptrdiff_t RunNotexLexState(Function &function,unsigned int kind,ptrdiff_t fallback){
 struct Context{Function &function;std::exception_ptr error;}context{function,{}};
 const auto callback=+[](void *opaque,unsigned int op,ptrdiff_t a,ptrdiff_t b,ptrdiff_t *result) noexcept {
  auto &context=*static_cast<Context *>(opaque);
  try{*result=context.function(op,a,b);return true;}catch(...){context.error=std::current_exception();return false;}
 };
 const auto result=notex_lex_state_policy(&context,callback,kind,fallback);
 if(context.error)std::rethrow_exception(context.error);return result;
}
}
const char *LexState::DescribeWordListSets() {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return reinterpret_cast<ptrdiff_t>(instance->DescribeWordListSets());}return 0;
 };
 return reinterpret_cast<const char *>(RunNotexLexState(native,0,reinterpret_cast<ptrdiff_t>(nullptr)));
}
int LexState::GetIdentifier() const {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return static_cast<ptrdiff_t>(instance->GetIdentifier());}return 0;
 };
 return static_cast<int>(RunNotexLexState(native,0,static_cast<ptrdiff_t>(0)));
}
const char *LexState::GetName() const {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return reinterpret_cast<ptrdiff_t>(instance->GetName());}return 0;
 };
 return reinterpret_cast<const char *>(RunNotexLexState(native,0,reinterpret_cast<ptrdiff_t>("")));
}
void *LexState::PrivateCall(int operation, void *pointer) {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return reinterpret_cast<ptrdiff_t>(instance->PrivateCall(operation, pointer));}return 0;
 };
 return reinterpret_cast<void *>(RunNotexLexState(native,0,reinterpret_cast<ptrdiff_t>(nullptr)));
}
const char *LexState::PropertyNames() {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return reinterpret_cast<ptrdiff_t>(instance->PropertyNames());}return 0;
 };
 return reinterpret_cast<const char *>(RunNotexLexState(native,0,reinterpret_cast<ptrdiff_t>(nullptr)));
}
TypeProperty LexState::PropertyType(const char *name) {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return static_cast<ptrdiff_t>(instance->PropertyType(name));}return 0;
 };
 return static_cast<TypeProperty>(RunNotexLexState(native,0,static_cast<ptrdiff_t>(TypeProperty::Boolean)));
}
const char *LexState::DescribeProperty(const char *name) {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return reinterpret_cast<ptrdiff_t>(instance->DescribeProperty(name));}return 0;
 };
 return reinterpret_cast<const char *>(RunNotexLexState(native,0,reinterpret_cast<ptrdiff_t>(nullptr)));
}
const char *LexState::PropGet(const char *key) const {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return reinterpret_cast<ptrdiff_t>(instance->PropertyGet(key));}return 0;
 };
 return reinterpret_cast<const char *>(RunNotexLexState(native,0,reinterpret_cast<ptrdiff_t>(nullptr)));
}
LineEndType LexState::LineEndTypesSupported() {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return static_cast<ptrdiff_t>(instance->LineEndTypesSupported());}return 0;
 };
 return static_cast<LineEndType>(RunNotexLexState(native,0,static_cast<ptrdiff_t>(LineEndType::Default)));
}
int LexState::AllocateSubStyles(int styleBase, int numberStyles) {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return static_cast<ptrdiff_t>(instance->AllocateSubStyles(styleBase, numberStyles));}return 0;
 };
 return static_cast<int>(RunNotexLexState(native,0,static_cast<ptrdiff_t>(-1)));
}
int LexState::SubStylesStart(int styleBase) {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return static_cast<ptrdiff_t>(instance->SubStylesStart(styleBase));}return 0;
 };
 return static_cast<int>(RunNotexLexState(native,0,static_cast<ptrdiff_t>(-1)));
}
int LexState::SubStylesLength(int styleBase) {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return static_cast<ptrdiff_t>(instance->SubStylesLength(styleBase));}return 0;
 };
 return static_cast<int>(RunNotexLexState(native,0,static_cast<ptrdiff_t>(0)));
}
int LexState::StyleFromSubStyle(int subStyle) {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return static_cast<ptrdiff_t>(instance->StyleFromSubStyle(subStyle));}return 0;
 };
 return static_cast<int>(RunNotexLexState(native,0,static_cast<ptrdiff_t>(0)));
}
int LexState::PrimaryStyleFromStyle(int style) {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return static_cast<ptrdiff_t>(instance->PrimaryStyleFromStyle(style));}return 0;
 };
 return static_cast<int>(RunNotexLexState(native,0,static_cast<ptrdiff_t>(0)));
}
int LexState::DistanceToSecondaryStyles() {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return static_cast<ptrdiff_t>(instance->DistanceToSecondaryStyles());}return 0;
 };
 return static_cast<int>(RunNotexLexState(native,0,static_cast<ptrdiff_t>(0)));
}
const char *LexState::GetSubStyleBases() {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return reinterpret_cast<ptrdiff_t>(instance->GetSubStyleBases());}return 0;
 };
 return reinterpret_cast<const char *>(RunNotexLexState(native,0,reinterpret_cast<ptrdiff_t>("")));
}
int LexState::NamedStyles() {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return static_cast<ptrdiff_t>(instance->NamedStyles());}return 0;
 };
 return static_cast<int>(RunNotexLexState(native,0,static_cast<ptrdiff_t>(-1)));
}
const char *LexState::NameOfStyle(int style) {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return reinterpret_cast<ptrdiff_t>(instance->NameOfStyle(style));}return 0;
 };
 return reinterpret_cast<const char *>(RunNotexLexState(native,0,reinterpret_cast<ptrdiff_t>(nullptr)));
}
const char *LexState::TagsOfStyle(int style) {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return reinterpret_cast<ptrdiff_t>(instance->TagsOfStyle(style));}return 0;
 };
 return reinterpret_cast<const char *>(RunNotexLexState(native,0,reinterpret_cast<ptrdiff_t>(nullptr)));
}
const char *LexState::DescriptionOfStyle(int style) {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return reinterpret_cast<ptrdiff_t>(instance->DescriptionOfStyle(style));}return 0;
 };
 return reinterpret_cast<const char *>(RunNotexLexState(native,0,reinterpret_cast<ptrdiff_t>(nullptr)));
}
void LexState::SetWordList(int n, const char *wl) {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return instance->WordListSet(n, wl);case 2:pdoc->ModifiedAt(first);break;}return 0;
 };
 RunNotexLexState(native,1,0);
}
void LexState::PropSet(const char *key, const char *val) {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return instance->PropertySet(key, val);case 2:pdoc->ModifiedAt(first);break;}return 0;
 };
 RunNotexLexState(native,1,0);
}
void LexState::SetIdentifiers(int style, const char *identifiers) {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:instance->SetIdentifiers(style, identifiers);return 0;case 2:pdoc->ModifiedAt(first);break;}return 0;
 };
 RunNotexLexState(native,2,0);
}
void LexState::FreeSubStyles() {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:instance->FreeSubStyles();return 0;}return 0;
 };
 RunNotexLexState(native,0,0);
}
int LexState::PropGetInt(const char *key, int defaultValue) const {
 auto native=[&](unsigned int op,ptrdiff_t first,ptrdiff_t)->ptrdiff_t {
  switch(op){case 0:return instance!=nullptr;case 1:return reinterpret_cast<ptrdiff_t>(instance->PropertyGet(key));}return 0;
 };
 return static_cast<int>(RunNotexLexState(native,3,static_cast<ptrdiff_t>(defaultValue)));
}

struct NotexPrintDefaults { int magnification, colour, wrap; };
struct NotexEditDefaults {
 int minimum; unsigned overstrike, buffered; int phases, width;
 unsigned blink, visible, ime; int cacheLevel; unsigned threads;
 int arrowHeight; unsigned reserved; size_t cacheSize;
};
static_assert(sizeof(NotexPrintDefaults)==12 && sizeof(NotexEditDefaults)==56);
extern "C" void notex_print_defaults(NotexPrintDefaults *) noexcept;
extern "C" void notex_edit_defaults(NotexEditDefaults *,size_t) noexcept;

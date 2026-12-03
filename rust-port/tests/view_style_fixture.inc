// Native platform binding substitute shared by both original and Rust-policy
// fixtures. Header/class definitions are generated from the untouched sources.
using namespace Scintilla;
using Scintilla::Internal::ColourRGBA;
using Scintilla::Internal::Point;
using Scintilla::Internal::PRectangle;
using Scintilla::Internal::XYPOSITION;
using Scintilla::Internal::FontSpecification;
using Scintilla::Internal::FontMeasurements;
using Scintilla::Internal::FontParameters;
using Scintilla::Internal::black;
using Scintilla::Internal::white;
using Scintilla::Internal::maximumByte;
using Scintilla::Internal::localeNameDefault;
constexpr unsigned int light=0xC0, mid=0x80, half=0x7F, quarter=0x3F;
constexpr int startExtendedStyles=0x100;
struct Trace {
	std::array<std::pair<int, long long>, 8192> events{};
	size_t count=0;
	int fail=-1;
	void Event(int operation, long long argument=0) {
		if (fail == static_cast<int>(count)) throw std::runtime_error("native surface");
		if (count < events.size()) events[count++]={operation, argument};
	}
};
class Font {
public:
	inline static Trace *trace=nullptr;
	FontParameters parameters;
	explicit Font(const FontParameters &parameters_) : parameters(parameters_) {}
	static std::shared_ptr<Font> Allocate(const FontParameters &parameters) {
		if (trace) trace->Event(2, std::llround(parameters.size * 1000));
		return std::make_shared<Font>(parameters);
	}
};
class Surface {
public:
	Trace trace;
	double ascent=10.75, descent=3.25, leading=1.25, average=7.25, space=5.5;
	int deviceOverride=0;
	void (*mutateStyles)(void *)=nullptr;
	void *mutationContext=nullptr;
	bool mutationDone=false;
	std::array<double,99> widths{};
	Surface() { widths.fill(7.); }
	int DeviceHeightFont(int value) { trace.Event(1, value); return deviceOverride ? deviceOverride : value + 17; }
	double Ascent(const Font *font) { trace.Event(3); return ascent + font->parameters.size / 10; }
	double Descent(const Font *font) { trace.Event(5); return descent + font->parameters.size / 100; }
	double InternalLeading(const Font *) { trace.Event(7); return leading; }
	double AverageCharWidth(const Font *) { trace.Event(9); if(mutateStyles && !mutationDone) {mutationDone=true;mutateStyles(mutationContext);} return average; }
	double WidthText(const Font *font, std::string_view text) { trace.Event(11, static_cast<long long>(text.size())); return font->parameters.size / 100 + text.size() * space; }
	void MeasureWidthsUTF8(const Font *, std::string_view text, double *positions) {
		trace.Event(13, text.size());
		constexpr std::string_view expected("Ayfi !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~");
		if (text != expected) throw std::runtime_error("ASCII metric sample");
		double previous=0;
		for (size_t index=0; index<text.size(); ++index) { previous += widths[index]; positions[index]=previous; }
	}
};
class XPM { int height; public: explicit XPM(int height_) : height(height_) {} int GetHeight() const noexcept { return height; } };
class RGBAImage { int height; public: explicit RGBAImage(int height_) : height(height_) {} int GetHeight() const noexcept { return height; } };
namespace Platform {
ColourRGBA Chrome() { return ColourRGBA(0x11,0x22,0x33); }
ColourRGBA ChromeHighlight() { return ColourRGBA(0x88,0x99,0xAA); }
const char *DefaultFont() { return "mock font"; }
}
#include "notex_view_style_fixture_classes.inc"

// Exercise Rust layout through the native call tip against the original.

#include <cassert>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <functional>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

#include "ScintillaTypes.h"
#include "Geometry.h"
#include "Platform.h"
#include "Position.h"
#include "CallTip.h"
#undef SCINTILLATYPES_H
#undef GEOMETRY_H
#undef PLATFORM_H
#undef PLAT_WIN
#undef CALLTIP_H
#define Scintilla NotexCallTipControlOriginal
#include "scintilla/include/ScintillaTypes.h"
#include "scintilla/src/Geometry.h"
#include "scintilla/src/Platform.h"
#include "scintilla/src/CallTip.h"
#undef Scintilla

namespace NotexCallTipControlOriginal::Internal {

Window::~Window() noexcept = default;
void Window::Destroy() noexcept { wid = nullptr; }
PRectangle Window::GetClientPosition() const { return PRectangle(); }
void Window::InvalidateAll() {}

}

#ifdef NOTEX_CALL_TIP_STANDALONE
namespace Scintilla::Internal {

Window::~Window() noexcept = default;
void Window::Destroy() noexcept { wid = nullptr; }
PRectangle Window::GetClientPosition() const { return PRectangle(); }
void Window::InvalidateAll() {}

}
#endif

namespace {

namespace Port = Scintilla::Internal;
namespace Original = NotexCallTipControlOriginal::Internal;

#define CALL_TIP_TYPES(Name, Engine, Style) \
	struct Name { \
		using Surface = Engine::Surface; \
		using SurfaceMode = Engine::SurfaceMode; \
		using Support = Style::Supports; \
		using Point = Engine::Point; \
		using Rectangle = Engine::PRectangle; \
		using Font = Engine::Font; \
		using Stroke = Engine::Stroke; \
		using Fill = Engine::Fill; \
		using FillStroke = Engine::FillStroke; \
		using Colour = Engine::ColourRGBA; \
		using ColourStop = Engine::ColourStop; \
		using ScreenLine = Engine::IScreenLine; \
		using ScreenLineLayout = Engine::IScreenLineLayout; \
	}

CALL_TIP_TYPES(PortTypes, Port, Scintilla);
CALL_TIP_TYPES(OriginalTypes, Original, NotexCallTipControlOriginal);
#undef CALL_TIP_TYPES

struct Drawing {
	char kind;
	std::vector<double> coordinates;
	std::string text;
	int colour;

	bool operator==(const Drawing &other) const {
		return kind == other.kind && coordinates == other.coordinates &&
			text == other.text && colour == other.colour;
	}
};

template <typename R>
std::vector<double> Coordinates(R rect) {
	return {rect.left, rect.top, rect.right, rect.bottom};
}

template <typename Types>
class RecordingSurface final : public Types::Surface {
	using Surface = typename Types::Surface;
	using Rectangle = typename Types::Rectangle;
	using Point = typename Types::Point;
	using Font = typename Types::Font;
	using Stroke = typename Types::Stroke;
	using Fill = typename Types::Fill;
	using FillStroke = typename Types::FillStroke;
	using Colour = typename Types::Colour;
	using ColourStop = typename Types::ColourStop;
	using ScreenLine = typename Types::ScreenLine;
	using ScreenLineLayout = typename Types::ScreenLineLayout;
	using GradientOptions = typename Surface::GradientOptions;
	using Ends = typename Surface::Ends;

public:
	std::vector<Drawing> drawn;
	bool throwOnMeasure = false;
	int failAt=0;
	int events=0;
	std::function<void(int)> hook;
	void Touch(){++events;if(hook)hook(events);if(failAt==events)throw std::runtime_error("call tip controlled surface failure");}

	void Init(void *) override {}
	void Init(void *, void *) override {}
	std::unique_ptr<Surface> AllocatePixMap(int, int) override { return {}; }
	void SetMode(typename Types::SurfaceMode) override {}
	void Release() noexcept override {}
	int SupportsFeature(typename Types::Support) noexcept override { return 0; }
	bool Initialised() override { return true; }
	int LogPixelsY() override { return 96; }
	int PixelDivisions() override { return 1; }
	int DeviceHeightFont(int points) override { return points; }
	void LineDraw(Point, Point, Stroke) override {}
	void PolyLine(const Point *, size_t, Stroke) override {}
	void Polygon(const Point *points, size_t count, FillStroke fill) override {
		Touch();
		Drawing shape{'p', {}, {}, fill.fill.colour.AsInteger()};
		for (size_t i = 0; i < count; ++i) {
			shape.coordinates.push_back(points[i].x);
			shape.coordinates.push_back(points[i].y);
		}
		drawn.push_back(shape);
	}
	void RectangleDraw(Rectangle, FillStroke) override {}
	void RectangleFrame(Rectangle, Stroke) override {}
	void FillRectangle(Rectangle rect, Fill fill) override {
		Touch();
		drawn.push_back({'f', Coordinates(rect), {}, fill.colour.AsInteger()});
	}
	void FillRectangleAligned(Rectangle, Fill) override {}
	void FillRectangle(Rectangle, Surface &) override {}
	void RoundedRectangle(Rectangle, FillStroke) override {}
	void AlphaRectangle(Rectangle, double, FillStroke) override {}
	void GradientRectangle(Rectangle, const std::vector<ColourStop> &, GradientOptions) override {}
	void DrawRGBAImage(Rectangle, int, int, const unsigned char *) override {}
	void Ellipse(Rectangle, FillStroke) override {}
	void Stadium(Rectangle, FillStroke, Ends) override {}
	void Copy(Rectangle, Point, Surface &) override {}
	std::unique_ptr<ScreenLineLayout> Layout(const ScreenLine *) override { return {}; }
	void DrawTextNoClip(Rectangle, const Font *, double, std::string_view, Colour, Colour) override {}
	void DrawTextClipped(Rectangle, const Font *, double, std::string_view, Colour, Colour) override {}
	void DrawTextTransparent(Rectangle rect, const Font *, double baseline, std::string_view text, Colour colour) override {
		Touch();
		Drawing line{'t', Coordinates(rect), std::string(text), colour.AsInteger()};
		line.coordinates.push_back(baseline);
		drawn.push_back(line);
	}
	void MeasureWidths(const Font *, std::string_view, double *) override {}
	double WidthText(const Font *, std::string_view text) override {
		Touch();
		if (throwOnMeasure)
			throw std::runtime_error("injected call tip measurement failure");
		drawn.push_back({'m', {}, std::string(text), 0});
		return 5.25 * static_cast<double>(text.size());
	}
	void DrawTextNoClipUTF8(Rectangle, const Font *, double, std::string_view, Colour, Colour) override {}
	void DrawTextClippedUTF8(Rectangle, const Font *, double, std::string_view, Colour, Colour) override {}
	void DrawTextTransparentUTF8(Rectangle, const Font *, double, std::string_view, Colour) override {}
	void MeasureWidthsUTF8(const Font *, std::string_view, double *) override {}
	double WidthTextUTF8(const Font *, std::string_view) override { return 0; }
	double Ascent(const Font *) override { Touch();return 10.75; }
	double Descent(const Font *) override { Touch();return 4.5; }
	double InternalLeading(const Font *) override { Touch();return 2.25; }
	double Height(const Font *) override { Touch();return 15.5; }
	double AverageCharWidth(const Font *) override { return 5.25; }
	void SetClip(Rectangle) override {}
	void PopClip() override {}
	void FlushCachedState() override {}
	void FlushDrawing() override {}
};

bool Compare() {
	Port::CallTip port;
	Original::CallTip original;
	RecordingSurface<PortTypes> current;
	RecordingSurface<OriginalTypes> before;
	const auto measurementFailureCaught = [](auto &tip, auto &surface, auto point) {
		surface.throwOnMeasure = true;
		bool caught = false;
		try {
			tip.CallTipStart(9, point, 18, "throw", 65001, &surface, {});
		} catch (const std::runtime_error &) {
			caught = true;
		}
		surface.throwOnMeasure = false;
		return caught;
	};
	if (!measurementFailureCaught(port, current, Port::Point()) ||
		!measurementFailureCaught(original, before, Original::Point()))
		return false;
	uint32_t random = 0x96306239;
	const auto next = [&]() {
		random = random * 1664525u + 1013904223u;
		return random >> 8;
	};
	constexpr std::string_view alphabet = "ab()\t\n\r\1\2\xce\xbb";
	for (int sample = 0; sample < 1800; ++sample) {
		std::string text;
		const size_t length = next() % 50;
		for (size_t index = 0; index < length; ++index)
			text += alphabet[next() % alphabet.size()];
		const int tab = static_cast<int>(next() % 11) - 2;
		const bool above = next() % 2 != 0;
		port.SetTabSize(tab);
		original.SetTabSize(tab);
		port.SetPosition(above);
		original.SetPosition(above);
		const auto placed = port.CallTipStart(9, Port::Point(17.25, 35.5), 18, text.c_str(), 65001, &current, {});
		const auto expected = original.CallTipStart(9, Original::Point(17.25, 35.5), 18, text.c_str(), 65001, &before, {});
		if (Coordinates(placed) != Coordinates(expected) || current.drawn != before.drawn) {
			std::fprintf(stderr, "Call tip measurement sample %d\n", sample);
			return false;
		}
		current.drawn.clear();
		before.drawn.clear();
		const size_t highlightStart = next() % 60;
		const size_t highlightEnd = next() % 60;
		port.SetHighlight(highlightStart, highlightEnd);
		original.SetHighlight(highlightStart, highlightEnd);
		port.PaintCT(&current);
		original.PaintCT(&before);
		if (current.drawn != before.drawn) {
			std::fprintf(stderr, "Call tip drawing sample %d\n", sample);
			return false;
		}
		current.drawn.clear();
		before.drawn.clear();
		for (int point = 0; point < 180; ++point) {
			const auto x = next() % 70;
			const auto y = next() % 120;
			port.MouseClick(Port::Point(x, y));
			original.MouseClick(Original::Point(x, y));
			if (port.clickPlace != original.clickPlace) {
				std::fprintf(stderr, "Call tip click sample %d, point %d\n", sample, point);
				return false;
			}
		}
		port.CallTipCancel();
		original.CallTipCancel();
		if (port.inCallTipMode != original.inCallTipMode)
			return false;
	}
	return true;
}

// `PaintContents(...) + insetX` leaves it to the compiler whether insetX is read
// before or after the call, and MSVC versions differ. When a hook changes insetX
// during that call, the right edge has two valid values.
constexpr int firstMeasureEvent=2,lastMeasureEvent=8,insetChange=4;
bool SamePlacement(const std::vector<double>&port,const std::vector<double>&original,int mutate){
 if(port==original)return true;
 if(mutate<firstMeasureEvent||mutate>lastMeasureEvent||port.size()!=4||original.size()!=4)return false;
 return port[0]==original[0]&&port[1]==original[1]&&port[3]==original[3]&&std::abs(port[2]-original[2])==insetChange;
}

bool CompareControlFailures(){
 size_t cases=0;
 for(int fault=0;fault<45;++fault)for(int mutate=0;mutate<24;++mutate){
  Port::CallTip p;Original::CallTip o;
  RecordingSurface<PortTypes> ps;RecordingSurface<OriginalTypes> os;
  ps.failAt=os.failAt=fault;
  const auto setup=[&](auto&tip,auto&surface){
   surface.hook=[&tip,mutate](int event){if(event==mutate){
    tip.SetPosition(true);tip.SetTabSize(7);tip.SetHighlight(7,2);
    tip.insetX=9;tip.widthArrow=13;tip.borderHeight=4;tip.verticalOffset=3;
   }};
  };
  setup(p,ps);setup(o,os);
  std::vector<double> pr,orr;bool pe=false,oe=false;
  try{pr=Coordinates(p.CallTipStart(11,Port::Point(-13.25,28.5),17,"a\1b\2\tcd\nef",65001,&ps,{}));p.PaintCT(&ps);}catch(const std::runtime_error&){pe=true;}
  try{orr=Coordinates(o.CallTipStart(11,Original::Point(-13.25,28.5),17,"a\1b\2\tcd\nef",65001,&os,{}));o.PaintCT(&os);}catch(const std::runtime_error&){oe=true;}
  if(pe!=oe||!SamePlacement(pr,orr,mutate)||ps.drawn!=os.drawn||ps.events!=os.events||p.inCallTipMode!=o.inCallTipMode||p.posStartCallTip!=o.posStartCallTip||p.clickPlace!=o.clickPlace||p.insetX!=o.insetX||p.widthArrow!=o.widthArrow){std::fprintf(stderr,"CallTip reentrant/fault mismatch fault=%d mutate=%d events=%d/%d shapes=%zu/%zu\n",fault,mutate,ps.events,os.events,ps.drawn.size(),os.drawn.size());for(auto v:pr)std::fprintf(stderr,"p%g,",v);for(auto v:orr)std::fprintf(stderr,"o%g,",v);std::fprintf(stderr," arrow=%d/%d inset=%d/%d pos=%lld/%lld\n",p.widthArrow,o.widthArrow,p.insetX,o.insetX,static_cast<long long>(p.posStartCallTip),static_cast<long long>(o.posStartCallTip));for(size_t i=0;i<ps.drawn.size()&&i<os.drawn.size();++i)if(!(ps.drawn[i]==os.drawn[i])){std::fprintf(stderr,"shape %zu %c/%c text %s/%s: ",i,ps.drawn[i].kind,os.drawn[i].kind,ps.drawn[i].text.c_str(),os.drawn[i].text.c_str());for(auto v:ps.drawn[i].coordinates)std::fprintf(stderr,"%g,",v);std::fprintf(stderr," vs ");for(auto v:os.drawn[i].coordinates)std::fprintf(stderr,"%g,",v);std::fprintf(stderr,"\n");break;}return false;}
  ps.failAt=os.failAt=0;ps.hook={};os.hook={};ps.events=os.events=0;ps.drawn.clear();os.drawn.clear();
  // A subsequent render and placement expose any retained half-completed state.
  p.PaintCT(&ps);o.PaintCT(&os);
  if(ps.drawn!=os.drawn||ps.events!=os.events)return false;
  if(Coordinates(p.CallTipStart(0,Port::Point(),1,"next",0,&ps,{}))!=Coordinates(o.CallTipStart(0,Original::Point(),1,"next",0,&os,{})))return false;
  for(int x=-8;x<48;++x)for(int y=-8;y<40;++y){p.MouseClick(Port::Point(x,y));o.MouseClick(Original::Point(x,y));if(p.clickPlace!=o.clickPlace)return false;}
  ++cases;
 }
 std::printf("CallTip full state/paint original differential passed: 1800 random cases + %zu reentrant/fault sequences\n",cases);return true;
}

}

extern "C" bool notex_compare_call_tip_control_reference() noexcept {
	try {
		return Compare()&&CompareControlFailures();
	} catch (...) {
		return false;
	}
}

#define Scintilla NotexCallTipControlOriginal
#include "scintilla/src/CallTip.cxx"
#include "scintilla/src/Geometry.cxx"
#undef Scintilla

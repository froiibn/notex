#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include "notex_editor_dispatch_headers.inc"
using namespace Scintilla;
using namespace Scintilla::Internal;
namespace NativeEditorDispatchReference {
#include "notex_editor_dispatch_helpers.inc"
struct Event{int code;ptrdiff_t position,length,lines,first,second;bool operator==(const Event &other)const{return code==other.code&&position==other.position&&length==other.length&&lines==other.lines&&first==other.first&&second==other.second;}};
class DispatchEditor final:public Editor {
	HWND owned=nullptr;bool captured=false;
public:
	std::vector<Event>events;
	DispatchEditor(){owned=CreateWindowExW(0,L"STATIC",L"",WS_POPUP,0,0,320,200,nullptr,nullptr,GetModuleHandleW(nullptr),nullptr);if(!owned)throw std::runtime_error("hidden editor host");wMain=owned;}
	~DispatchEditor()override{if(owned)DestroyWindow(owned);}
	void Initialise()override{}
	void SetHorizontalScrollPos()override{events.push_back({-1,0,0,0,0,0});}
	bool ModifyScrollBars(Sci::Line maximum,Sci::Line page)override{events.push_back({-2,maximum,page,0,0,0});return false;}
	void Copy()override{events.push_back({-3,0,0,0,0,0});}
	void Paste()override{events.push_back({-4,0,0,0,0,0});}
	void ClaimSelection()override{events.push_back({-5,0,0,0,0,0});}
	void NotifyChange()override{events.push_back({-6,0,0,0,0,0});}
	void NotifyParent(NotificationData event)override{events.push_back({static_cast<int>(event.nmhdr.code),event.position,event.length,event.linesAdded,static_cast<ptrdiff_t>(event.wParam),event.lParam});}
	void CopyToClipboard(const SelectionText &text)override{events.push_back({-7,static_cast<ptrdiff_t>(text.LengthWithTerminator()),0,0,0,0});}
	void SetMouseCapture(bool value)override{captured=value;}
	bool HaveMouseCapture()override{return captured;}
	std::string UTF8FromEncoded(std::string_view value)const override{return std::string(value);}
	std::string EncodedFromUTF8(std::string_view value)const override{return std::string(value);}
	sptr_t DefWndProc(Message message,uptr_t first,sptr_t second)override{events.push_back({-8,static_cast<int>(message),static_cast<ptrdiff_t>(first),second,0,0});return -919;}
	sptr_t Original(Message,uptr_t,sptr_t);
	void Reset(bool recording){pdoc->SetReadOnly(false);pdoc->DeleteChars(0,pdoc->Length());pdoc->InsertString(0,"alpha\r\nbeta\nlast",16);sel.SetSelection(SelectionRange(3,1));recordingMacro=recording;events.clear();}
	std::string Text()const{std::string text(pdoc->Length(),'\0');pdoc->GetCharRange(text.data(),0,text.size());return text;}
	std::string Selections()const{return sel.ToString();}
	std::vector<sptr_t> State(bool migrated){
		std::vector<sptr_t> result;
		const Message getters[]{Message::GetTabWidth,Message::GetIndent,Message::GetReadOnly,Message::GetWrapMode,Message::GetWrapVisualFlags,Message::GetWrapVisualFlagsLocation,Message::GetWrapStartIndent,Message::GetWrapIndentMode,Message::GetLayoutCache,Message::GetScrollWidth,Message::GetEndAtLastLine,Message::GetCaretSticky,Message::GetHScrollBar,Message::GetVScrollBar,Message::GetHighlightGuide,Message::GetCodePage,Message::GetMargins,Message::GetCaretLineVisible,Message::GetCaretLineLayer,Message::GetCaretLineBackAlpha,Message::GetCaretLineFrame,Message::GetSelAlpha,Message::GetSelectionLayer,Message::GetCaretStyle,Message::GetCaretWidth,Message::GetViewEOL,Message::GetZoom,Message::GetFontQuality,Message::GetOvertype,Message::GetSelectionMode,Message::GetCurrentPos,Message::GetAnchor,Message::GetAllLinesVisible};
		for(const auto message:getters)result.push_back(migrated?WndProc(message,0,0):Original(message,0,0));
		for(size_t index=0;index<vs.markers.size();++index){const auto &marker=vs.markers[index];result.push_back(static_cast<int>(marker.markType));result.push_back(marker.fore.AsInteger());result.push_back(marker.back.AsInteger());result.push_back(marker.backSelected.AsInteger());result.push_back(static_cast<int>(marker.alpha));result.push_back(static_cast<int>(marker.layer));}
		for(const auto &margin:vs.ms){result.push_back(static_cast<int>(margin.style));result.push_back(margin.width);result.push_back(margin.mask);result.push_back(margin.sensitive);result.push_back(static_cast<int>(margin.cursor));result.push_back(margin.back.AsInteger());}
		for(const auto &indicator:vs.indicators){result.push_back(static_cast<int>(indicator.sacNormal.style));result.push_back(indicator.sacNormal.fore.AsInteger());result.push_back(static_cast<int>(indicator.sacHover.style));result.push_back(indicator.sacHover.fore.AsInteger());result.push_back(static_cast<int>(indicator.attributes));result.push_back(indicator.under);result.push_back(indicator.fillAlpha);result.push_back(indicator.outlineAlpha);}
		return result;
	}
};
#include "notex_reference_editor_dispatch.inc"
bool Compare(){
	DispatchEditor original,port;
	struct Case{Message message;uptr_t first;sptr_t second;};
	const Case cases[]{{Message::GetTextLength,0,0},{Message::GetLineCount,0,0},{Message::SetTabWidth,3,0},{Message::GetTabWidth,0,0},{Message::SetWrapMode,1,0},{Message::GetWrapMode,0,0},{Message::SetSel,2,7},{Message::GetCurrentPos,0,0},{Message::GetAnchor,0,0},{Message::SetReadOnly,1,0},{Message::GetReadOnly,0,0},{Message::SetZoom,1,0},{Message::GetZoom,0,0},{static_cast<Message>(999999),0,0}};
	size_t checked=0;
	auto compare=[&](const Case &test,bool recording,char *buffer=nullptr,size_t size=0){
		original.Reset(recording);port.Reset(recording);if(buffer)std::memset(buffer,0x5a,size);
		const auto first=original.Original(test.message,test.first,test.second);const std::string output=buffer?std::string(buffer,size):std::string();const auto firstState=original.State(false);
		if(buffer)std::memset(buffer,0x5a,size);
		const auto second=port.WndProc(test.message,test.first,test.second);
		const auto secondState=port.State(true);
		++checked;
		if(first!=second||original.Text()!=port.Text()||original.Selections()!=port.Selections()||firstState!=secondState||original.events!=port.events||(buffer&&output!=std::string(buffer,size))){std::fprintf(stderr,"Real Editor dispatch mismatch message=%d first=%llu second=%td recording=%d results=%td/%td events=%zu/%zu states=%d\n",static_cast<int>(test.message),static_cast<unsigned long long>(test.first),test.second,recording,first,second,original.events.size(),port.events.size(),firstState==secondState);return false;}return true;
	};
	for(bool recording:{false,true}){
		for(const auto &test:cases)if(!compare(test,recording))return false;
		const Message guarded[]{Message::MarkerDefine,Message::MarkerSymbolDefined,Message::MarkerSetFore,Message::MarkerSetBack,Message::MarkerSetBackSelected,Message::MarkerSetForeTranslucent,Message::MarkerSetBackTranslucent,Message::MarkerSetBackSelectedTranslucent,Message::MarkerSetStrokeWidth,Message::MarkerSetAlpha,Message::MarkerSetLayer,Message::MarkerGetLayer,Message::SetMarginTypeN,Message::GetMarginTypeN,Message::SetMarginWidthN,Message::GetMarginWidthN,Message::SetMarginMaskN,Message::GetMarginMaskN,Message::SetMarginSensitiveN,Message::GetMarginSensitiveN,Message::SetMarginCursorN,Message::GetMarginCursorN,Message::SetMarginBackN,Message::GetMarginBackN,Message::IndicSetStyle,Message::IndicGetStyle,Message::IndicSetFore,Message::IndicGetFore,Message::IndicSetHoverStyle,Message::IndicGetHoverStyle,Message::IndicSetHoverFore,Message::IndicGetHoverFore,Message::IndicSetFlags,Message::IndicGetFlags,Message::IndicSetUnder,Message::IndicGetUnder,Message::IndicSetAlpha,Message::IndicGetAlpha,Message::IndicSetOutlineAlpha,Message::IndicGetOutlineAlpha,Message::IndicSetStrokeWidth,Message::IndicGetStrokeWidth,Message::BraceHighlightIndicator,Message::BraceBadLightIndicator};
		for(const auto message:guarded)for(const uptr_t index:{uptr_t(0),uptr_t(1),uptr_t(4),uptr_t(31),uptr_t(32),uptr_t(35),uptr_t(255),~uptr_t(0)})for(const sptr_t value:{sptr_t(-1),sptr_t(0),sptr_t(1),sptr_t(255),sptr_t(256),sptr_t(1000)})if(!compare({message,index,value},recording))return false;
		const Message scalars[]{Message::SetCaretLineVisible,Message::SetCaretLineLayer,Message::SetCaretLineBackAlpha,Message::SetSelAlpha,Message::SetSelectionLayer,Message::SetCaretStyle,Message::SetCaretWidth,Message::SetLayoutCache,Message::SetCaretSticky,Message::SetFontQuality,Message::SetViewEOL,Message::SetOvertype,Message::SetPrintWrapMode};
		for(const auto message:scalars)for(const uptr_t value:{uptr_t(0),uptr_t(1),uptr_t(2),uptr_t(3),uptr_t(20),uptr_t(255),uptr_t(256),~uptr_t(0)})if(!compare({message,value,0},recording))return false;
		char output[256];for(const Message message:{Message::GetText,Message::GetLine,Message::GetCurLine,Message::GetSelText})for(const uptr_t value:{uptr_t(0),uptr_t(1),uptr_t(2),uptr_t(8),uptr_t(128)})if(!compare({message,value,reinterpret_cast<sptr_t>(output)},recording,output,sizeof(output)))return false;
		for(const Message message:{Message::SetSel,Message::SetSelectionStart,Message::SetSelectionEnd,Message::SetCurrentPos,Message::SetAnchor,Message::PositionRelative,Message::PositionRelativeCodeUnits,Message::LineFromPosition,Message::PositionFromLine,Message::LineLength,Message::MarkerPrevious})for(const uptr_t value:{uptr_t(0),uptr_t(1),uptr_t(3),uptr_t(16),~uptr_t(0)})for(const sptr_t second:{sptr_t(-1),sptr_t(0),sptr_t(2),sptr_t(16)})if(!compare({message,value,second},recording))return false;
		const char replacement[]="new\r\ntext";for(const Message message:{Message::SetText,Message::ReplaceSel,Message::InsertText,Message::AddText})for(const uptr_t value:{uptr_t(0),uptr_t(1),uptr_t(3)}){if(!compare({message,value,reinterpret_cast<sptr_t>(replacement)},recording))return false;if(!compare({message,value,0},recording))return false;}
	}
	std::printf("Compared %zu actual Editor dispatch scenarios with original bodies, output buffers, state and macro/notification traces\n",checked);
	std::puts("PASS real Editor original message routing, document/selection state, native host notifications and macro hooks");return true;
}
}
extern "C" bool notex_compare_editor_dispatch_reference(){try{return NativeEditorDispatchReference::Compare();}catch(const std::exception &error){std::fprintf(stderr,"Editor dispatch fixture error: %s\n",error.what());return false;}}

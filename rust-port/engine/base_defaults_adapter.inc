namespace {
struct NotexBaseDefaults {int popup,listType,listWidth,multiple;};
extern "C" NotexBaseDefaults notex_base_defaults() noexcept;
}
ScintillaBase::ScintillaBase(){
	static_assert(static_cast<int>(PopUp::All)==1&&static_cast<int>(MultiAutoComplete::Once)==0);
	const auto defaults=notex_base_defaults();
	displayPopupMenu=static_cast<PopUp>(defaults.popup);
	listType=defaults.listType;
	maxListWidth=defaults.listWidth;
	multiAutoCMode=static_cast<MultiAutoComplete>(defaults.multiple);
}

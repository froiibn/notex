PrintParameters::PrintParameters() noexcept {
 NotexPrintDefaults state{}; notex_print_defaults(&state);
 magnification=state.magnification;
 colourMode=static_cast<PrintOption>(state.colour);
 wrapState=static_cast<Wrap>(state.wrap);
}
EditView::EditView() {
 NotexEditDefaults state{}; notex_edit_defaults(&state,positionCacheDefaultSize);
 tabWidthMinimumPixels=state.minimum;
 drawOverstrikeCaret=state.overstrike!=0;
 bufferedDraw=state.buffered!=0;
 phasesDraw=static_cast<PhasesDraw>(state.phases);
 lineWidthMaxSeen=state.width;
 additionalCaretsBlink=state.blink!=0;
 additionalCaretsVisible=state.visible!=0;
 imeCaretBlockOverride=state.ime!=0;
 llc.SetLevel(static_cast<LineCache>(state.cacheLevel));
 posCache=CreatePositionCache();
 posCache->SetSize(state.cacheSize);
 maxLayoutThreads=state.threads;
 tabArrowHeight=state.arrowHeight;
 customDrawTabArrow=nullptr;
 customDrawWrapMarker=nullptr;
}

use super::Settings;
#[test]
fn original_native_names_import_all_supplemental_policy_groups_and_roundtrip(){
    let root=std::env::temp_dir().join(format!("notex-pref-import-{}",std::process::id()));let _=std::fs::remove_dir_all(&root);std::fs::create_dir_all(&root).unwrap();
    let xml=r#"<NotepadPlus><History inSubMenu="yes"/><GUIConfigs>
<GUIConfig name="DialogFont" size="12" fontName="맑은 고딕"/>
<GUIConfig name="TabBar" reduce="no" drawTopBar="no" drawInactiveTab="no"/>
<GUIConfig name="DarkMode" enable="yes" colorTone="32" darkTbFluentColor="9" darkTbFluentCustomColor="197121" darkTbFluentMono="yes" darkTabIconSet="2" customColorMain="197121"/>
<GUIConfig name="MISC" hideMenuRightShortcuts="yes" writeTechnologyEngine="2" docPeekOnTab="yes" docPeekOnMap="yes" muteSounds="yes" enableFoldCmdToggable="yes" isFawSymlinkAllowed="yes"/>
<GUIConfig name="ScintillaPrimaryView" selectedTextForegroundSingleColor="yes" disableAdvancedScrolling="yes" npcMode="2" npcCustomColor="yes" npcIncludeCcUniEOL="yes" npcNoInputC0="no" borderWidth="7"/>
<GUIConfig name="Print" lineNumber="no" formFeedPageBreak="yes" printOption="4" headerLeft="$(FULL_CURRENT_PATH)" headerMiddle="中" headerRight="R" footerLeft="L" footerMiddle="$(CURRENT_PRINTING_PAGE)" footerRight="F" headerFontName="Consolas" headerFontStyle="3" headerFontSize="14" footerFontName="Arial" footerFontStyle="2" footerFontSize="9" margeLeft="11" margeTop="12" margeRight="13" margeBottom="14"/>
<GUIConfig name="MarkAll" matchCase="yes" wholeWordOnly="no"/>
<GUIConfig name="SmartHighLight" matchCase="yes" wholeWordOnly="no" useFindSettings="yes" onAnotherView="yes">no</GUIConfig>
<GUIConfig name="TagsMatchHighLight" TagAttrHighLight="no" HighLightNonHtmlZone="yes">no</GUIConfig>
<GUIConfig name="Searching" fillDirFieldFromActiveDoc="yes" fillFindFieldWithSelected="no" fillFindFieldSelectCaret="no" fillFindWhatThreshold="27" inSelectionAutocheckThreshold="13" monospacedFontFindDlg="yes" findDlgAlwaysVisible="yes"/>
<GUIConfig name="TaskList">no</GUIConfig><GUIConfig name="MRU">no</GUIConfig><GUIConfig name="CheckHistoryFiles">yes</GUIConfig><GUIConfig name="titleBar" short="yes"/>
<GUIConfig name="multiInst" setting="2" clipboardHistory="yes" documentList="yes" characterPanel="yes" folderAsWorkspace="yes" projectPanels="yes" documentMap="yes" fuctionList="yes" pluginPanels="yes"/>
<GUIConfig name="wordCharList" useDefault="no" charsAdded="$@"/>
<GUIConfig name="delimiterSelection" leftmostDelimiter="91" rightmostDelimiter="93" delimiterSelectionOnEntireDocument="yes"/>
<GUIConfig name="largeFileRestriction" allowSmartHilite="yes" allowBraceMatch="yes" suppress2GBWarning="yes"/>
<GUIConfig name="workspaceExt">nppws</GUIConfig><GUIConfig name="noUpdate" intervalDays="30" autoUpdateMode="2">no</GUIConfig>
</GUIConfigs></NotepadPlus>"#;
    std::fs::write(root.join("config.xml"),xml).unwrap();let s=Settings::read(&root).unwrap();
    assert_eq!((s.dialog_font.as_str(),s.dialog_font_size),("맑은 고딕",12));assert!(!s.tab_reduce&&!s.tab_active_bar&&!s.tab_inactive_colour);
    assert_eq!((s.dark_tone,s.toolbar_colour,s.toolbar_custom_colour,s.dark_colours[0]),(32,9,0x010203,0x010203));assert!(s.toolbar_monochrome&&s.tab_alternate_icons);
    assert!(s.hide_menu_shortcuts&&s.peek_tabs&&s.peek_document_map&&s.mute_sounds&&s.fold_toggle&&s.workspace_symlinks);assert_eq!(s.rendering_technology,2);
    assert!(s.selection_single_foreground&&s.disable_advanced_scrolling&&s.nonprinting_codepoint&&s.nonprinting_custom_colour&&s.nonprinting_include_controls&&!s.prevent_control_input);assert_eq!(s.border_width,7);
    assert!(!s.print.line_numbers&&s.print.form_feed&&s.print.header_bold&&s.print.header_italic&&!s.print.footer_bold&&s.print.footer_italic);assert_eq!(s.print.colour_mode,4);assert_eq!(s.print.margins,[11,12,13,14]);assert_eq!(s.print.header,["$(FULL_CURRENT_PATH)","中","R"]);assert_eq!(s.print.footer,["L","$(CURRENT_PRINTING_PAGE)","F"]);assert_eq!((s.print.header_size,s.print.footer_size),(14,9));
    assert!(s.mark_match_case&&!s.mark_whole_word&&!s.smart_highlight&&s.smart_match_case&&!s.smart_whole_word&&s.smart_find_settings&&s.smart_another_view&&!s.tag_highlight&&!s.tag_attributes&&s.tag_non_html);
    assert!(s.search_fill_directory&&!s.search_fill_selection&&!s.search_fill_word&&s.search_monospace&&s.search_remains_open);assert_eq!((s.search_fill_limit,s.selection_threshold),(27,13));
    assert!(!s.document_switcher&&!s.switcher_mru&&s.check_recent_files&&s.short_title&&s.recent_in_submenu);assert_eq!(s.instance_mode,2);assert_eq!(s.keep_panels_without_session,[true;8]);assert!(s.custom_word_characters&&s.delimiter_multiline);assert_eq!(s.word_characters,"$@");assert_eq!((s.delimiter_open.as_str(),s.delimiter_close.as_str()),("[","]"));assert!(s.large_allow_smart&&s.large_allow_braces&&s.suppress_large_warning);assert_eq!(s.workspace_extension,"nppws");assert_eq!((s.update_mode,s.update_interval_days),(2,30));
    std::fs::write(root.join("preferences-extra.json"),serde_json::to_vec(&s).unwrap()).unwrap();assert_eq!(Settings::read(&root).unwrap(),s);std::fs::remove_dir_all(root).unwrap();
}

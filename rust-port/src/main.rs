#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(not(target_os = "windows"))]
compile_error!("This port requires Windows.");

#[cfg(target_os = "windows")]
mod a68k_lexer;
#[cfg(target_os = "windows")]
mod ada_lexer;
#[cfg(target_os = "windows")]
mod apdl_lexer;
#[cfg(target_os = "windows")]
mod app;
#[cfg(target_os = "windows")]
mod app_info;
#[cfg(target_os = "windows")]
mod asn1_lexer;
#[cfg(target_os = "windows")]
mod asy_lexer;
#[cfg(target_os = "windows")]
mod auto_indent;
#[cfg(target_os = "windows")]
mod ave_lexer;
#[cfg(target_os = "windows")]
mod avs_lexer;
#[cfg(target_os = "windows")]
mod batch_lexer;
#[cfg(target_os = "windows")]
mod bibtex_lexer;
#[cfg(target_os = "windows")]
mod bullant_lexer;
#[cfg(target_os = "windows")]
include!(concat!(env!("OUT_DIR"), "/notex_ported_lexers.rs"));

#[cfg(target_os = "windows")]
mod change_history;
#[cfg(target_os = "windows")]
mod character_panel;
#[cfg(target_os = "windows")]
mod cil_lexer;
#[cfg(target_os = "windows")]
mod cli;
#[cfg(target_os = "windows")]
mod clipboard_formats;
#[cfg(target_os = "windows")]
mod clipboard_history;
#[cfg(target_os = "windows")]
mod cmake_lexer;
#[cfg(target_os = "windows")]
mod column_editor;
#[cfg(target_os = "windows")]
mod command_finder;
#[cfg(target_os = "windows")]
mod comments;
#[cfg(target_os = "windows")]
mod compare;
#[cfg(target_os = "windows")]
mod completion;
#[cfg(target_os = "windows")]
mod conf_lexer;
#[cfg(target_os = "windows")]
mod cpp_lexer;
mod crontab_lexer;
mod csound_lexer;
#[cfg(target_os = "windows")]
mod dark_mode;
#[cfg(target_os = "windows")]
mod date_time;
#[cfg(target_os = "windows")]
mod dialog_layout;
#[cfg(target_os = "windows")]
mod diff_lexer;
#[cfg(target_os = "windows")]
mod divider;
#[cfg(target_os = "windows")]
mod dmap_lexer;
#[cfg(target_os = "windows")]
mod dmis_lexer;
#[cfg(target_os = "windows")]
mod document;
#[cfg(target_os = "windows")]
mod document_info;
#[cfg(target_os = "windows")]
mod document_list;
#[cfg(target_os = "windows")]
mod document_map;
#[cfg(target_os = "windows")]
mod document_switcher;
#[cfg(target_os = "windows")]
mod dpi;
mod edge_guides;
#[cfg(target_os = "windows")]
mod edifact_lexer;
#[cfg(target_os = "windows")]
mod edit_ops;
#[cfg(target_os = "windows")]
mod editor;
#[cfg(target_os = "windows")]
mod editing_engine;
#[cfg(target_os = "windows")]
mod editor_scrollbars;
#[cfg(target_os = "windows")]
mod editor_settings;
#[cfg(target_os = "windows")]
mod elevated_save;
mod uninstall;
#[cfg(target_os = "windows")]
mod eiffel_lexer;
mod escript_lexer;
#[cfg(target_os = "windows")]
mod external_reload;
#[cfg(target_os = "windows")]
mod file_backup;
mod file_dialog_settings;
#[cfg(target_os = "windows")]
mod file_load;
#[cfg(target_os = "windows")]
mod encrypted_file;
#[cfg(target_os = "windows")]
mod password_prompt;
#[cfg(target_os = "windows")]
mod updater;
#[cfg(target_os = "windows")]
mod file_ops;
#[cfg(target_os = "windows")]
mod file_rename;
#[cfg(target_os = "windows")]
mod find_char;
#[cfg(target_os = "windows")]
mod flagship_lexer;
#[cfg(target_os = "windows")]
mod folding;
#[cfg(target_os = "windows")]
mod forth_lexer;
#[cfg(target_os = "windows")]
mod function_list;
#[cfg(target_os = "windows")]
mod gap_lexer;
#[cfg(target_os = "windows")]
mod gui4cli_lexer;
#[cfg(target_os = "windows")]
mod hash_tools;
#[cfg(target_os = "windows")]
mod html_lexer;
#[cfg(target_os = "windows")]
mod icon_geometry;
#[cfg(target_os = "windows")]
mod identity;
#[cfg(target_os = "windows")]
mod incremental_search;
#[cfg(target_os = "windows")]
mod inno_lexer;
#[cfg(target_os = "windows")]
mod instance;
#[cfg(windows)]
mod internet_search;
#[cfg(target_os = "windows")]
mod json_lexer;
#[cfg(target_os = "windows")]
mod kix_lexer;
#[cfg(target_os = "windows")]
mod language_menu_editor;
#[cfg(target_os = "windows")]
mod large_utf8_loader;
#[cfg(target_os = "windows")]
mod legacy_settings;
mod lexlib;
#[cfg(target_os = "windows")]
mod native_regex_policy;
mod sci;
#[cfg(test)]
#[path = "../tests/engine/mod.rs"]
mod engine_tests;
#[cfg(target_os = "windows")]
mod native_regex_format;
#[cfg(target_os = "windows")]
mod lexer_initial_style;
#[cfg(target_os = "windows")]
mod scintilla_windows_cursor;
#[cfg(target_os = "windows")]
mod scintilla_windows_input_tables;
#[cfg(target_os = "windows")]
mod scintilla_windows_formats;
#[cfg(target_os = "windows")]
mod scintilla_windows_policy;
#[cfg(target_os = "windows")]
mod native_regex_controller;
#[cfg(target_os = "windows")]
mod boost_regex_engine;
#[cfg(target_os = "windows")]
mod lexer_catalogue;
#[cfg(target_os = "windows")]
mod lisp_lexer;
#[cfg(target_os = "windows")]
mod literal_search;
#[cfg(target_os = "windows")]
mod localization;
mod lot_lexer;
#[cfg(target_os = "windows")]
mod lout_lexer;
#[cfg(target_os = "windows")]
mod macros;
#[cfg(target_os = "windows")]
mod make_lexer;
mod markdown_preview;
#[cfg(target_os = "windows")]
mod matching_pairs;
#[cfg(target_os = "windows")]
mod maxima_lexer;
mod menu_hover;
mod metapost_lexer;
#[cfg(target_os = "windows")]
mod mmixal_lexer;
#[cfg(target_os = "windows")]
mod mssql_lexer;
#[cfg(target_os = "windows")]
mod native_scrollbars;
#[cfg(target_os = "windows")]
mod navigation;
#[cfg(target_os = "windows")]
mod opal_lexer;
mod panel_widths;
#[cfg(target_os = "windows")]
mod plain_lexer;
#[cfg(target_os = "windows")]
mod plm_lexer;
#[cfg(target_os = "windows")]
mod plugin_admin;
mod plugin_api;
#[cfg(target_os = "windows")]
mod plugin_dock;
mod plugin_encoding;
#[cfg(target_os = "windows")]
mod plugin_lexer;
mod plugin_ffi;
#[cfg(target_os = "windows")]
mod plugin_session;
#[cfg(target_os = "windows")]
mod plugins;
#[cfg(target_os = "windows")]
mod po_lexer;
#[cfg(target_os = "windows")]
mod pov_lexer;
#[cfg(target_os = "windows")]
mod powershell_lexer;
#[cfg(target_os = "windows")]
mod preferences;
#[cfg(target_os = "windows")]
mod printing;
#[cfg(target_os = "windows")]
mod projects;
#[cfg(target_os = "windows")]
mod prompt;
#[cfg(target_os = "windows")]
mod props_lexer;
#[cfg(target_os = "windows")]
mod ps_lexer;
#[cfg(target_os = "windows")]
mod python_lexer;
#[cfg(target_os = "windows")]
mod quick_open;
#[cfg(target_os = "windows")]
mod r_lexer;
#[cfg(target_os = "windows")]
mod rebol_lexer;
#[cfg(target_os = "windows")]
mod recent;
#[cfg(target_os = "windows")]
mod recovery_settings;
#[cfg(target_os = "windows")]
mod registry_lexer;
#[cfg(target_os = "windows")]
mod results_navigation;
#[cfg(target_os = "windows")]
mod run_commands;
#[cfg(target_os = "windows")]
mod rust_lexer;
#[cfg(target_os = "windows")]
mod sas_lexer;
#[cfg(windows)]
mod scintilla_autocomplete;
#[cfg(target_os = "windows")]
mod scintilla_byte_classes;
#[cfg(target_os = "windows")]
mod scintilla_case;
#[cfg(target_os = "windows")]
mod scintilla_character;
#[cfg(target_os = "windows")]
mod scintilla_keymap;
#[cfg(target_os = "windows")]
mod scintilla_unicode;
#[cfg(target_os = "windows")]
mod scriptol_lexer;
#[cfg(target_os = "windows")]
mod search;
#[cfg(target_os = "windows")]
mod search_files;
#[cfg(target_os = "windows")]
mod search_result_lexer;
#[cfg(target_os = "windows")]
mod selection_mark;
#[cfg(target_os = "windows")]
mod session;
#[cfg(target_os = "windows")]
mod session_xml;
#[cfg(target_os = "windows")]
mod shell_registration;
#[cfg(target_os = "windows")]
mod shortcut_mapper;
#[cfg(target_os = "windows")]
mod shortcuts_xml;
#[cfg(target_os = "windows")]
mod sinex_lexer;
#[cfg(target_os = "windows")]
mod smalltalk_lexer;
#[cfg(target_os = "windows")]
mod sml_lexer;
#[cfg(target_os = "windows")]
mod sorcus_lexer;
#[cfg(target_os = "windows")]
mod specman_lexer;
#[cfg(target_os = "windows")]
mod spice_lexer;
#[cfg(target_os = "windows")]
mod split_layout;
#[cfg(target_os = "windows")]
mod stata_lexer;
#[cfg(target_os = "windows")]
mod status_bar;
#[cfg(target_os = "windows")]
mod sttxt_lexer;
#[cfg(target_os = "windows")]
mod style_configurator;
#[cfg(target_os = "windows")]
mod builtin_panels;
#[cfg(windows)]
mod preferences_recent_menu;
#[cfg(target_os = "windows")]
mod builtin_panels_model;
#[cfg(target_os = "windows")]
mod panel_state_file;
#[cfg(target_os = "windows")]
mod workspace_virtual;
#[cfg(target_os = "windows")]
mod workspace_virtual_model;
#[cfg(target_os = "windows")]
mod workspace_virtual_codec;
#[cfg(target_os = "windows")]
mod svg_icons;
#[cfg(target_os = "windows")]
mod tab_colors;
#[cfg(target_os = "windows")]
mod tab_drag;
#[cfg(target_os = "windows")]
mod tal_lexer;
#[cfg(target_os = "windows")]
mod tcl_lexer;
#[cfg(windows)]
mod text_direction;
mod theme_preferences;
#[cfg(target_os = "windows")]
mod toml_lexer;
#[cfg(target_os = "windows")]
mod toolbar;
#[cfg(target_os = "windows")]
mod toolbar_band;
#[cfg(target_os = "windows")]
mod toolbar_icons;
#[cfg(target_os = "windows")]
mod toolbar_visibility;
#[cfg(target_os = "windows")]
mod tooltips;
#[cfg(target_os = "windows")]
mod tray;
#[cfg(target_os = "windows")]
mod udl_manager;
#[cfg(target_os = "windows")]
mod unicode_search;
#[cfg(target_os = "windows")]
mod url_links;
#[cfg(windows)]
mod url_scheme_settings;
#[cfg(target_os = "windows")]
mod vb_lexer;
#[cfg(target_os = "windows")]
mod view_mode;
#[cfg(target_os = "windows")]
mod view_settings;
#[cfg(target_os = "windows")]
mod window_manager;
#[cfg(target_os = "windows")]
mod word_boundary;
#[cfg(target_os = "windows")]
mod workbench;
#[cfg(windows)]
mod ui_design;
mod ui_text;
#[cfg(windows)]
mod confirmation;
#[cfg(target_os = "windows")]
mod workspace;
#[cfg(target_os = "windows")]
mod x12_lexer;
#[cfg(target_os = "windows")]
mod yaml_lexer;

#[cfg(target_os = "windows")]
fn main() {
    if let Some(code) = elevated_save::dispatch() {
        std::process::exit(code as i32);
    }
    if let Some(code) = uninstall::dispatch() {
        std::process::exit(code as i32);
    }
    if let Err(error) = app::run() {
        app::show_error(std::ptr::null_mut(), "Could not start the editor", &error);
        std::process::exit(1);
    }
}

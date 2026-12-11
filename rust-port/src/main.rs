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
mod editor_scrollbars;
#[cfg(target_os = "windows")]
mod editor_settings;
#[cfg(target_os = "windows")]
mod elevated_save;
#[cfg(target_os = "windows")]
mod eiffel_lexer;
mod escript_lexer;
#[cfg(target_os = "windows")]
mod external_reload;
#[cfg(target_os = "windows")]
mod file_backup;
mod file_dialog_settings;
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
#[cfg(target_os = "windows")]
mod lexilla_support;
#[cfg(target_os = "windows")]
mod lexilla_word_list;
mod lexlib;
#[cfg(target_os = "windows")]
mod lexer_base;
#[cfg(target_os = "windows")]
mod lexer_access;
#[cfg(target_os = "windows")]
mod lexer_options;
#[cfg(target_os = "windows")]
mod lexer_character_set;
#[cfg(target_os = "windows")]
mod lexer_shared;
#[cfg(target_os = "windows")]
mod native_regex_policy;
#[cfg(target_os = "windows")]
mod scintilla_cell_styles;
#[cfg(target_os = "windows")]
mod scintilla_line_index;
#[cfg(target_os = "windows")]
mod scintilla_line_vector;
#[cfg(target_os = "windows")]
mod scintilla_cell_edit;
#[cfg(target_os = "windows")]
mod scintilla_edit_model;
#[cfg(target_os = "windows")]
mod scintilla_unique_string;
#[cfg(target_os = "windows")]
mod scintilla_key_map;
#[cfg(target_os = "windows")]
mod native_regex_format;
#[cfg(target_os = "windows")]
mod scintilla_view_style;
#[cfg(target_os = "windows")]
mod scintilla_margin_view;
#[cfg(target_os = "windows")]
mod scintilla_cell_history;
#[cfg(target_os = "windows")]
mod scintilla_cell_measure;
#[cfg(target_os = "windows")]
mod scintilla_cell_basic;
#[cfg(target_os = "windows")]
mod scintilla_cell_control;
#[cfg(target_os = "windows")]
mod scintilla_cell_style_apply;
#[cfg(target_os = "windows")]
mod scintilla_document_brace;
#[cfg(target_os = "windows")]
mod scintilla_document_clock;
#[cfg(target_os = "windows")]
mod scintilla_base_policy;
#[cfg(target_os = "windows")]
mod scintilla_base_extra;
#[cfg(target_os = "windows")]
mod scintilla_cell_position_residual;
#[cfg(target_os = "windows")]
mod scintilla_document_last_child_control;
#[cfg(target_os = "windows")]
mod lexer_sparse_control;
#[cfg(target_os = "windows")]
mod lexer_constructor_extras;
#[cfg(target_os = "windows")]
mod lexer_initial_style;
#[cfg(target_os = "windows")]
mod scintilla_document_count_stream;
#[cfg(target_os = "windows")]
mod scintilla_editor_dispatch_math;
#[cfg(target_os = "windows")]
mod scintilla_wrap_adapter_control;
#[cfg(target_os = "windows")]
mod native_lexer_span;
#[cfg(target_os = "windows")]
mod lexer_tail_controllers;
#[cfg(target_os = "windows")]
mod lexer_front_controllers;
#[cfg(target_os = "windows")]
mod lexer_front_helpers;
#[cfg(target_os = "windows")]
mod lexer_derived_properties;
#[cfg(target_os = "windows")]
mod lexer_getter_residual;
#[cfg(target_os = "windows")]
mod lexer_metadata_extras;
#[cfg(target_os = "windows")]
mod lexer_support_remaining;
#[cfg(target_os = "windows")]
mod lexer_support;
#[cfg(target_os = "windows")]
mod lexer_substyles_control;
#[cfg(target_os = "windows")]
mod scintilla_document_boundary_control;
#[cfg(target_os = "windows")]
mod scintilla_run_adapter_control;
#[cfg(target_os = "windows")]
mod scintilla_per_line_markers;
#[cfg(target_os = "windows")]
mod scintilla_per_line_int_control;
#[cfg(target_os = "windows")]
mod scintilla_per_line_annotation_control;
#[cfg(target_os = "windows")]
mod scintilla_windows_d2d_global;
#[cfg(target_os = "windows")]
mod scintilla_undo_remaining;
#[cfg(target_os = "windows")]
mod scintilla_marker_drawing;
#[cfg(target_os = "windows")]
mod scintilla_engine_defaults;
#[cfg(target_os = "windows")]
mod scintilla_view_constructor;
#[cfg(target_os = "windows")]
mod scintilla_position_residual;
#[cfg(target_os = "windows")]
mod scintilla_document_small;
#[cfg(target_os = "windows")]
mod scintilla_selection_defaults;
#[cfg(target_os = "windows")]
mod native_lexer_inline;
#[cfg(target_os = "windows")]
mod native_lexer_access_controller;
#[cfg(target_os = "windows")]
mod native_lexer_base_controller;
#[cfg(target_os = "windows")]
mod native_wordlist_controller;
#[cfg(target_os = "windows")]
mod native_lexer_keyword_extra;
#[cfg(target_os = "windows")]
mod scintilla_loader_cache_control;
#[cfg(target_os = "windows")]
mod scintilla_change_log_control;
#[cfg(target_os = "windows")]
mod scintilla_images_controller;
#[cfg(target_os = "windows")]
mod scintilla_unicode_trim_control;
#[cfg(target_os = "windows")]
mod scintilla_storage_adapter_control;
#[cfg(target_os = "windows")]
mod scintilla_line_storage_control;
#[cfg(target_os = "windows")]
mod scintilla_undo_append_control;
#[cfg(target_os = "windows")]
mod scintilla_windows_d2d_bitmap;
#[cfg(target_os = "windows")]
mod scintilla_windows_d2d_text;
#[cfg(target_os = "windows")]
mod scintilla_windows_d2d_font;
#[cfg(target_os = "windows")]
mod scintilla_windows_d2d_blob;
#[cfg(target_os = "windows")]
mod scintilla_windows_d2d_layout;
#[cfg(target_os = "windows")]
mod scintilla_geometry_header;
#[cfg(target_os = "windows")]
mod scintilla_windows_platform_cursor;
#[cfg(target_os = "windows")]
mod scintilla_editor_ensure_visible;
#[cfg(target_os = "windows")]
mod native_lexer_policy;
#[cfg(target_os = "windows")]
mod scintilla_small_state_headers;
#[cfg(target_os = "windows")]
mod scintilla_call_tip_control;
#[cfg(target_os = "windows")]
mod scintilla_scaled_vector_control;
#[cfg(target_os = "windows")]
mod scintilla_adapter_selectors;
#[cfg(target_os = "windows")]
mod scintilla_change_stack_control;
#[cfg(target_os = "windows")]
mod scintilla_annotations_controller;
#[cfg(target_os = "windows")]
mod scintilla_autocomplete_controller;
#[cfg(target_os = "windows")]
mod scintilla_listbox_lifecycle;
#[cfg(target_os = "windows")]
mod scintilla_windows_gdi_draw;
#[cfg(target_os = "windows")]
mod scintilla_windows_d2d_state;
#[cfg(target_os = "windows")]
mod scintilla_windows_d2d_draw;
#[cfg(target_os = "windows")]
mod scintilla_windows_platform_resources;
#[cfg(target_os = "windows")]
mod scintilla_windows_platform_geometry;
#[cfg(target_os = "windows")]
mod scintilla_sparse_vector;
#[cfg(target_os = "windows")]
mod scintilla_elapsed_period;
#[cfg(target_os = "windows")]
mod scintilla_core_character_headers;
#[cfg(target_os = "windows")]
mod scintilla_listbox_items;
#[cfg(target_os = "windows")]
mod scintilla_listbox_geometry;
#[cfg(target_os = "windows")]
mod scintilla_listbox_measure;
#[cfg(target_os = "windows")]
mod scintilla_listbox_draw;
#[cfg(target_os = "windows")]
mod scintilla_listbox_window;
#[cfg(target_os = "windows")]
mod scintilla_windows_gdi_text;
#[cfg(target_os = "windows")]
mod scintilla_windows_platform_dpi;
#[cfg(target_os = "windows")]
mod scintilla_editor_defaults;
#[cfg(target_os = "windows")]
mod scintilla_editor_hover;
#[cfg(target_os = "windows")]
mod scintilla_editor_notifications;
#[cfg(target_os = "windows")]
mod scintilla_editor_modified;
#[cfg(target_os = "windows")]
mod scintilla_selection_header;
#[cfg(target_os = "windows")]
mod scintilla_view_remaining_policy;
#[cfg(target_os = "windows")]
mod scintilla_windows_surface_header;
#[cfg(target_os = "windows")]
mod scintilla_windows_gdi_state;
#[cfg(target_os = "windows")]
mod scintilla_windows_shell;
#[cfg(target_os = "windows")]
mod scintilla_windows_leaf;
#[cfg(target_os = "windows")]
mod scintilla_windows_hanja;
#[cfg(target_os = "windows")]
mod scintilla_windows_render_lifecycle;
#[cfg(target_os = "windows")]
mod scintilla_windows_render_params;
#[cfg(target_os = "windows")]
mod scintilla_editor_text_io;
#[cfg(target_os = "windows")]
mod scintilla_editor_folding;
#[cfg(target_os = "windows")]
mod scintilla_editor_surface_geometry;
#[cfg(target_os = "windows")]
mod scintilla_editor_visibility;
#[cfg(target_os = "windows")]
mod scintilla_editor_caret_view;
#[cfg(target_os = "windows")]
mod scintilla_editor_document_swap;
#[cfg(target_os = "windows")]
mod scintilla_editor_results;
#[cfg(target_os = "windows")]
mod scintilla_windows_message_sci;
#[cfg(target_os = "windows")]
mod scintilla_windows_wnd_proc;
#[cfg(target_os = "windows")]
mod scintilla_windows_thunks;
#[cfg(target_os = "windows")]
mod scintilla_windows_paint;
#[cfg(target_os = "windows")]
mod scintilla_editor_style_messages;
#[cfg(target_os = "windows")]
mod scintilla_editor_styling;
#[cfg(target_os = "windows")]
mod scintilla_editor_replace;
#[cfg(target_os = "windows")]
mod scintilla_editor_history;
#[cfg(target_os = "windows")]
mod scintilla_editor_selection_messages;
#[cfg(target_os = "windows")]
mod scintilla_windows_wheel;
#[cfg(target_os = "windows")]
mod scintilla_windows_message_lifecycle;
#[cfg(target_os = "windows")]
mod scintilla_windows_message_edit;
#[cfg(target_os = "windows")]
mod scintilla_windows_message_key;
#[cfg(target_os = "windows")]
mod scintilla_windows_message_mouse;
#[cfg(target_os = "windows")]
mod scintilla_windows_render_basic;
#[cfg(target_os = "windows")]
mod scintilla_windows_render_creation;
#[cfg(target_os = "windows")]
mod scintilla_editor_clipboard;
#[cfg(target_os = "windows")]
mod scintilla_editor_wrapping;
#[cfg(target_os = "windows")]
mod scintilla_editor_paint;
#[cfg(target_os = "windows")]
mod scintilla_editor_search;
#[cfg(target_os = "windows")]
mod scintilla_run_threads;
#[cfg(target_os = "windows")]
mod scintilla_document_find_policy;
#[cfg(target_os = "windows")]
mod scintilla_windows_caret;
#[cfg(target_os = "windows")]
mod scintilla_windows_cursor;
#[cfg(target_os = "windows")]
mod scintilla_windows_bounds;
#[cfg(target_os = "windows")]
mod scintilla_windows_codec;
#[cfg(target_os = "windows")]
mod scintilla_windows_fold;
#[cfg(target_os = "windows")]
mod scintilla_windows_com;
#[cfg(target_os = "windows")]
mod scintilla_editor_viewport;
#[cfg(target_os = "windows")]
mod scintilla_editor_policy_header;
#[cfg(target_os = "windows")]
mod scintilla_selection_text;
#[cfg(target_os = "windows")]
mod scintilla_editor_transfer;
#[cfg(target_os = "windows")]
mod scintilla_windows_ime_reconvert;
#[cfg(target_os = "windows")]
mod scintilla_windows_im_context;
#[cfg(target_os = "windows")]
mod scintilla_windows_runtime;
#[cfg(target_os = "windows")]
mod scintilla_document_transform;
#[cfg(target_os = "windows")]
mod scintilla_document_helpers;
#[cfg(target_os = "windows")]
mod scintilla_document_eol_controller;
#[cfg(target_os = "windows")]
mod scintilla_document_guards;
#[cfg(target_os = "windows")]
mod scintilla_document_column_controller;
#[cfg(target_os = "windows")]
mod scintilla_editor_mouse_move;
#[cfg(target_os = "windows")]
mod scintilla_editor_legacy_full;
#[cfg(target_os = "windows")]
mod scintilla_editor_helpers;
#[cfg(target_os = "windows")]
mod scintilla_editor_dispatch;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_foreground;
#[cfg(target_os = "windows")]
mod scintilla_view_defaults;
#[cfg(target_os = "windows")]
mod scintilla_break_finder;
#[cfg(target_os = "windows")]
mod scintilla_break_construct;
#[cfg(target_os = "windows")]
mod scintilla_windows_input_tables;
#[cfg(target_os = "windows")]
mod scintilla_windows_ime_basic;
#[cfg(target_os = "windows")]
mod scintilla_windows_ime_inline;
#[cfg(target_os = "windows")]
mod scintilla_editor_pointer;
#[cfg(target_os = "windows")]
mod scintilla_editor_mouse;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_print;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_eol;
#[cfg(target_os = "windows")]
mod scintilla_representation_storage;
#[cfg(target_os = "windows")]
mod scintilla_windows_text;
#[cfg(target_os = "windows")]
mod scintilla_editor_character;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_indicators;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_paint;
#[cfg(target_os = "windows")]
mod scintilla_base_completion_start;
#[cfg(target_os = "windows")]
mod scintilla_base_dispatch;
#[cfg(target_os = "windows")]
mod scintilla_windows_drag;
#[cfg(target_os = "windows")]
mod scintilla_windows_drop_data;
#[cfg(target_os = "windows")]
mod scintilla_windows_clipboard;
#[cfg(target_os = "windows")]
mod scintilla_windows_paste;
#[cfg(target_os = "windows")]
mod scintilla_editor_input;
#[cfg(target_os = "windows")]
mod scintilla_editor_indent;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_carets;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_eol_annotation;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_fold_lines;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_indicator_rect;
#[cfg(target_os = "windows")]
mod scintilla_base_calltip;
#[cfg(target_os = "windows")]
mod scintilla_windows_scroll;
#[cfg(target_os = "windows")]
mod scintilla_windows_formats;
#[cfg(target_os = "windows")]
mod scintilla_editor_rectangular;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_annotation;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_block_caret;
#[cfg(target_os = "windows")]
mod scintilla_document_decode_policy;
#[cfg(target_os = "windows")]
mod scintilla_document_defaults;
#[cfg(target_os = "windows")]
mod scintilla_cell_types;
#[cfg(target_os = "windows")]
mod scintilla_windows_policy;
#[cfg(target_os = "windows")]
mod scintilla_base_shell;
#[cfg(target_os = "windows")]
mod scintilla_lex_state;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_selection_paint;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_line;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_guides;
#[cfg(target_os = "windows")]
mod scintilla_editor_caret;
#[cfg(target_os = "windows")]
mod scintilla_editor_selection_core;
#[cfg(target_os = "windows")]
mod scintilla_editor_positioning;
#[cfg(target_os = "windows")]
mod scintilla_line_layout;
#[cfg(target_os = "windows")]
mod scintilla_document_character_policy;
#[cfg(target_os = "windows")]
mod scintilla_document_indent_control;
#[cfg(target_os = "windows")]
mod scintilla_editor_scroll;
#[cfg(target_os = "windows")]
mod scintilla_editor_navigation;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_decoration;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_background;
#[cfg(target_os = "windows")]
mod scintilla_line_layout_cache;
#[cfg(target_os = "windows")]
mod scintilla_document_header;
#[cfg(target_os = "windows")]
mod scintilla_document_sequence;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_fill;
#[cfg(target_os = "windows")]
mod scintilla_editor_commands;
#[cfg(target_os = "windows")]
mod native_regex_controller;
#[cfg(target_os = "windows")]
mod boost_regex_engine;
#[cfg(target_os = "windows")]
mod scintilla_line_tabs;
#[cfg(target_os = "windows")]
mod scintilla_lex_interface;
#[cfg(target_os = "windows")]
mod scintilla_document_styling;
#[cfg(target_os = "windows")]
mod scintilla_document_watchers;
#[cfg(target_os = "windows")]
mod scintilla_document_mutation;
#[cfg(target_os = "windows")]
mod scintilla_document_undo;
#[cfg(target_os = "windows")]
mod scintilla_document_annotations;
#[cfg(target_os = "windows")]
mod scintilla_document_configuration;
#[cfg(target_os = "windows")]
mod scintilla_document_markers;
#[cfg(target_os = "windows")]
mod scintilla_split_vector;
#[cfg(target_os = "windows")]
mod scintilla_partitioning;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_state;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_hit;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_measure;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_layout;
#[cfg(target_os = "windows")]
mod scintilla_edit_view_styled;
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
mod sci;
#[cfg(windows)]
mod scintilla_annotation_runs;
#[cfg(windows)]
mod scintilla_annotation_width;
#[cfg(windows)]
mod scintilla_annotations;
#[cfg(windows)]
mod scintilla_autocomplete;
#[cfg(windows)]
mod scintilla_brace_overlay;
#[cfg(target_os = "windows")]
mod scintilla_byte_classes;
#[cfg(windows)]
mod scintilla_call_tip;
#[cfg(target_os = "windows")]
mod scintilla_case;
#[cfg(windows)]
mod scintilla_cell_delete_lines;
#[cfg(windows)]
mod scintilla_cell_encoding;
#[cfg(windows)]
mod scintilla_cell_insert_lines;
#[cfg(windows)]
mod scintilla_cell_line_end_reset;
#[cfg(windows)]
mod scintilla_change_history;
#[cfg(target_os = "windows")]
mod scintilla_character;
#[cfg(target_os = "windows")]
mod scintilla_contraction;
#[cfg(windows)]
mod scintilla_dbcs;
#[cfg(windows)]
mod scintilla_decoration;
#[cfg(windows)]
mod scintilla_document_boundary_find;
#[cfg(windows)]
mod scintilla_document_columns;
#[cfg(windows)]
mod scintilla_document_count;
#[cfg(windows)]
mod scintilla_document_decode;
#[cfg(windows)]
mod scintilla_document_eol;
#[cfg(windows)]
mod scintilla_document_find;
mod scintilla_document_fold_highlight;
mod scintilla_document_folded_find;
#[cfg(windows)]
mod scintilla_document_indent;
mod scintilla_document_last_child;
mod scintilla_document_legacy_find;
mod scintilla_document_paragraph;
mod scintilla_document_position;
#[cfg(windows)]
mod scintilla_document_segments;
#[cfg(windows)]
mod scintilla_document_trim;
mod scintilla_document_word_move;
mod scintilla_document_word_part;
#[cfg(windows)]
mod scintilla_edit_caret;
mod scintilla_editor_line_reverse;
mod scintilla_editor_lines_join;
mod scintilla_editor_lines_split;
mod scintilla_editor_move_lines;
mod scintilla_editor_rectangular_paste;
#[cfg(windows)]
mod scintilla_eol_badge;
#[cfg(windows)]
mod scintilla_fold_marker;
#[cfg(windows)]
mod scintilla_fold_stroke;
#[cfg(windows)]
mod scintilla_geometry;
#[cfg(windows)]
mod scintilla_images;
#[cfg(windows)]
mod scintilla_indicator;
#[cfg(target_os = "windows")]
mod scintilla_keymap;
#[cfg(windows)]
mod scintilla_line_levels;
#[cfg(windows)]
mod scintilla_line_markers;
#[cfg(windows)]
mod scintilla_line_wrap;
#[cfg(windows)]
mod scintilla_multiline_annotation;
#[cfg(windows)]
mod scintilla_position_cache;
#[cfg(windows)]
mod scintilla_representations;
#[cfg(target_os = "windows")]
mod scintilla_run_styles;
#[cfg(windows)]
mod scintilla_scaled_vector;
#[cfg(windows)]
mod scintilla_selection;
#[cfg(windows)]
mod scintilla_style;
#[cfg(windows)]
mod scintilla_subline_lookup;
#[cfg(windows)]
mod scintilla_undo_policy;
#[cfg(target_os = "windows")]
mod scintilla_unicode;
#[cfg(windows)]
mod scintilla_view_caret;
#[cfg(windows)]
mod scintilla_wrap_marker;
#[cfg(windows)]
mod scintilla_x_positions;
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
    if let Err(error) = app::run() {
        app::show_error(std::ptr::null_mut(), "Could not start the editor", &error);
        std::process::exit(1);
    }
}

#![cfg(all(windows, feature = "native-lexer-reference-tests"))]

#[path = "../src/lexer_support.rs"]
mod lexer_support;
#[path = "../src/sci/mod.rs"]
mod sci;
#[path = "sci_cell_buffer_reference.rs"]
mod sci_cell_buffer_reference;

include!(concat!(env!("OUT_DIR"), "/notex_ported_lexers.rs"));

#[path = "lexer_fixtures/reference.rs"]
mod ported_lexer_reference;
#[path = "../src/lexilla_support.rs"]
mod lexilla_support;
#[path = "../src/lexilla_word_list.rs"]
mod lexilla_word_list;
#[path = "../src/lexer_base.rs"]
mod lexer_base;
#[path = "../src/lexer_access.rs"]
mod lexer_access;
#[path = "../src/lexer_options.rs"]
mod lexer_options;
#[path = "../src/lexer_character_set.rs"]
mod lexer_character_set;
#[path = "../src/lexer_shared.rs"]
mod lexer_shared;
#[path = "../src/native_regex_policy.rs"]
mod native_regex_policy;
#[path = "../src/scintilla_cell_styles.rs"]
mod scintilla_cell_styles;
#[path = "../src/scintilla_line_index.rs"]
mod scintilla_line_index;
#[path = "../src/scintilla_line_vector.rs"]
mod scintilla_line_vector;
#[path = "../src/scintilla_cell_edit.rs"]
mod scintilla_cell_edit;
#[path = "../src/scintilla_edit_model.rs"]
mod scintilla_edit_model;
#[path = "../src/scintilla_unique_string.rs"]
mod scintilla_unique_string;
#[path = "../src/scintilla_key_map.rs"]
mod scintilla_key_map;
#[path = "../src/native_regex_format.rs"]
mod native_regex_format;
#[path = "../src/scintilla_view_style.rs"]
mod scintilla_view_style;
#[path = "../src/scintilla_margin_view.rs"]
mod scintilla_margin_view;
#[path = "../src/scintilla_cell_history.rs"]
mod scintilla_cell_history;
#[path = "../src/scintilla_cell_measure.rs"]
mod scintilla_cell_measure;
#[path = "../src/scintilla_cell_basic.rs"]
mod scintilla_cell_basic;
#[path = "../src/scintilla_cell_control.rs"]
mod scintilla_cell_control;
#[path = "../src/scintilla_cell_style_apply.rs"]
mod scintilla_cell_style_apply;
#[path = "../src/scintilla_document_brace.rs"]
mod scintilla_document_brace;
#[path = "../src/scintilla_document_clock.rs"]
mod scintilla_document_clock;
#[path = "../src/scintilla_base_policy.rs"]
mod scintilla_base_policy;
#[path = "../src/scintilla_base_extra.rs"]
mod scintilla_base_extra;
#[path = "../src/scintilla_cell_position_residual.rs"]
mod scintilla_cell_position_residual;
#[path = "../src/scintilla_document_last_child_control.rs"]
mod scintilla_document_last_child_control;
#[path = "../src/lexer_sparse_control.rs"]
mod lexer_sparse_control;
#[path = "../src/lexer_constructor_extras.rs"]
mod lexer_constructor_extras;
#[path = "../src/lexer_initial_style.rs"]
mod lexer_initial_style;
#[path = "../src/scintilla_document_count_stream.rs"]
mod scintilla_document_count_stream;
#[path = "../src/scintilla_editor_dispatch_math.rs"]
mod scintilla_editor_dispatch_math;
#[path = "../src/scintilla_wrap_adapter_control.rs"]
mod scintilla_wrap_adapter_control;
#[path = "../src/native_lexer_span.rs"]
mod native_lexer_span;
#[path = "../src/lexer_tail_controllers.rs"]
mod lexer_tail_controllers;
#[path = "../src/lexer_front_controllers.rs"]
mod lexer_front_controllers;
#[path = "../src/lexer_front_helpers.rs"]
mod lexer_front_helpers;
#[path = "../src/lexer_derived_properties.rs"]
mod lexer_derived_properties;
#[path = "../src/lexer_getter_residual.rs"]
mod lexer_getter_residual;
#[path = "../src/lexer_metadata_extras.rs"]
mod lexer_metadata_extras;
#[path = "../src/lexer_support_remaining.rs"]
mod lexer_support_remaining;
#[path = "../src/lexer_substyles_control.rs"]
mod lexer_substyles_control;
#[path = "../src/scintilla_document_boundary_control.rs"]
mod scintilla_document_boundary_control;
#[path = "../src/scintilla_run_adapter_control.rs"]
mod scintilla_run_adapter_control;
#[path = "../src/scintilla_per_line_markers.rs"]
mod scintilla_per_line_markers;
#[path = "../src/scintilla_per_line_int_control.rs"]
mod scintilla_per_line_int_control;
#[path = "../src/scintilla_per_line_annotation_control.rs"]
mod scintilla_per_line_annotation_control;
#[path = "../src/scintilla_windows_d2d_global.rs"]
mod scintilla_windows_d2d_global;
#[path = "../src/scintilla_undo_remaining.rs"]
mod scintilla_undo_remaining;
#[path = "../src/scintilla_marker_drawing.rs"]
mod scintilla_marker_drawing;
#[path = "../src/scintilla_engine_defaults.rs"]
mod scintilla_engine_defaults;
#[path = "../src/scintilla_view_constructor.rs"]
mod scintilla_view_constructor;
#[path = "../src/scintilla_position_residual.rs"]
mod scintilla_position_residual;
#[path = "../src/scintilla_document_small.rs"]
mod scintilla_document_small;
#[path = "../src/scintilla_selection_defaults.rs"]
mod scintilla_selection_defaults;
#[path = "../src/native_lexer_inline.rs"]
mod native_lexer_inline;
#[path = "../src/native_lexer_access_controller.rs"]
mod native_lexer_access_controller;
#[path = "../src/native_lexer_base_controller.rs"]
mod native_lexer_base_controller;
#[path = "../src/native_wordlist_controller.rs"]
mod native_wordlist_controller;
#[path = "../src/native_lexer_keyword_extra.rs"]
mod native_lexer_keyword_extra;
#[path = "../src/scintilla_loader_cache_control.rs"]
mod scintilla_loader_cache_control;
#[path = "../src/scintilla_change_log_control.rs"]
mod scintilla_change_log_control;
#[path = "../src/scintilla_images_controller.rs"]
mod scintilla_images_controller;
#[path = "../src/scintilla_unicode_trim_control.rs"]
mod scintilla_unicode_trim_control;
#[path = "../src/scintilla_storage_adapter_control.rs"]
mod scintilla_storage_adapter_control;
#[path = "../src/scintilla_line_storage_control.rs"]
mod scintilla_line_storage_control;
#[path = "../src/scintilla_undo_append_control.rs"]
mod scintilla_undo_append_control;
#[path = "../src/scintilla_windows_d2d_bitmap.rs"]
mod scintilla_windows_d2d_bitmap;
#[path = "../src/scintilla_windows_d2d_text.rs"]
mod scintilla_windows_d2d_text;
#[path = "../src/scintilla_windows_d2d_font.rs"]
mod scintilla_windows_d2d_font;
#[path = "../src/scintilla_windows_d2d_blob.rs"]
mod scintilla_windows_d2d_blob;
#[path = "../src/scintilla_windows_d2d_layout.rs"]
mod scintilla_windows_d2d_layout;
#[path = "../src/scintilla_geometry_header.rs"]
mod scintilla_geometry_header;
#[path = "../src/scintilla_windows_platform_cursor.rs"]
mod scintilla_windows_platform_cursor;
#[path = "../src/scintilla_editor_ensure_visible.rs"]
mod scintilla_editor_ensure_visible;
#[path = "../src/native_lexer_policy.rs"]
mod native_lexer_policy;
#[path = "../src/scintilla_small_state_headers.rs"]
mod scintilla_small_state_headers;
#[path = "../src/scintilla_call_tip_control.rs"]
mod scintilla_call_tip_control;
#[path = "../src/scintilla_scaled_vector_control.rs"]
mod scintilla_scaled_vector_control;
#[path = "../src/scintilla_adapter_selectors.rs"]
mod scintilla_adapter_selectors;
#[path = "../src/scintilla_change_stack_control.rs"]
mod scintilla_change_stack_control;
#[path = "../src/scintilla_annotations_controller.rs"]
mod scintilla_annotations_controller;
#[path = "../src/scintilla_autocomplete_controller.rs"]
mod scintilla_autocomplete_controller;
#[path = "../src/scintilla_listbox_lifecycle.rs"]
mod scintilla_listbox_lifecycle;
#[path = "../src/scintilla_windows_gdi_draw.rs"]
mod scintilla_windows_gdi_draw;
#[path = "../src/scintilla_windows_d2d_state.rs"]
mod scintilla_windows_d2d_state;
#[path = "../src/scintilla_windows_d2d_draw.rs"]
mod scintilla_windows_d2d_draw;
#[path = "../src/scintilla_windows_platform_resources.rs"]
mod scintilla_windows_platform_resources;
#[path = "../src/scintilla_windows_platform_geometry.rs"]
mod scintilla_windows_platform_geometry;
#[path = "../src/scintilla_sparse_vector.rs"]
mod scintilla_sparse_vector;
#[path = "../src/scintilla_elapsed_period.rs"]
mod scintilla_elapsed_period;
#[path = "../src/scintilla_core_character_headers.rs"]
mod scintilla_core_character_headers;
#[path = "../src/scintilla_listbox_items.rs"]
mod scintilla_listbox_items;
#[path = "../src/scintilla_listbox_geometry.rs"]
mod scintilla_listbox_geometry;
#[path = "../src/scintilla_listbox_measure.rs"]
mod scintilla_listbox_measure;
#[path = "../src/scintilla_listbox_draw.rs"]
mod scintilla_listbox_draw;
#[path = "../src/scintilla_listbox_window.rs"]
mod scintilla_listbox_window;
#[path = "../src/scintilla_windows_gdi_text.rs"]
mod scintilla_windows_gdi_text;
#[path = "../src/scintilla_windows_platform_dpi.rs"]
mod scintilla_windows_platform_dpi;
#[path = "../src/scintilla_editor_defaults.rs"]
mod scintilla_editor_defaults;
#[path = "../src/scintilla_editor_hover.rs"]
mod scintilla_editor_hover;
#[path = "../src/scintilla_editor_notifications.rs"]
mod scintilla_editor_notifications;
#[path = "../src/scintilla_editor_modified.rs"]
mod scintilla_editor_modified;
#[path = "../src/scintilla_selection_header.rs"]
mod scintilla_selection_header;
#[path = "../src/scintilla_view_remaining_policy.rs"]
mod scintilla_view_remaining_policy;
#[path = "../src/scintilla_windows_surface_header.rs"]
mod scintilla_windows_surface_header;
#[path = "../src/scintilla_windows_gdi_state.rs"]
mod scintilla_windows_gdi_state;
#[path = "../src/scintilla_windows_shell.rs"]
mod scintilla_windows_shell;
#[path = "../src/scintilla_windows_leaf.rs"]
mod scintilla_windows_leaf;
#[path = "../src/scintilla_windows_hanja.rs"]
mod scintilla_windows_hanja;
#[path = "../src/scintilla_windows_render_lifecycle.rs"]
mod scintilla_windows_render_lifecycle;
#[path = "../src/scintilla_windows_render_params.rs"]
mod scintilla_windows_render_params;
#[path = "../src/scintilla_editor_text_io.rs"]
mod scintilla_editor_text_io;
#[path = "../src/scintilla_editor_folding.rs"]
mod scintilla_editor_folding;
#[path = "../src/scintilla_editor_surface_geometry.rs"]
mod scintilla_editor_surface_geometry;
#[path = "../src/scintilla_editor_visibility.rs"]
mod scintilla_editor_visibility;
#[path = "../src/scintilla_editor_caret_view.rs"]
mod scintilla_editor_caret_view;
#[path = "../src/scintilla_editor_document_swap.rs"]
mod scintilla_editor_document_swap;
#[path = "../src/scintilla_editor_results.rs"]
mod scintilla_editor_results;
#[path = "../src/scintilla_windows_message_sci.rs"]
mod scintilla_windows_message_sci;
#[path = "../src/scintilla_windows_wnd_proc.rs"]
mod scintilla_windows_wnd_proc;
#[path = "../src/scintilla_windows_thunks.rs"]
mod scintilla_windows_thunks;
#[path = "../src/scintilla_windows_paint.rs"]
mod scintilla_windows_paint;
#[path = "../src/scintilla_editor_style_messages.rs"]
mod scintilla_editor_style_messages;
#[path = "../src/scintilla_editor_styling.rs"]
mod scintilla_editor_styling;
#[path = "../src/scintilla_editor_replace.rs"]
mod scintilla_editor_replace;
#[path = "../src/scintilla_editor_history.rs"]
mod scintilla_editor_history;
#[path = "../src/scintilla_editor_selection_messages.rs"]
mod scintilla_editor_selection_messages;
#[path = "../src/scintilla_windows_wheel.rs"]
mod scintilla_windows_wheel;
#[path = "../src/scintilla_windows_message_lifecycle.rs"]
mod scintilla_windows_message_lifecycle;
#[path = "../src/scintilla_windows_message_edit.rs"]
mod scintilla_windows_message_edit;
#[path = "../src/scintilla_windows_message_key.rs"]
mod scintilla_windows_message_key;
#[path = "../src/scintilla_windows_message_mouse.rs"]
mod scintilla_windows_message_mouse;
#[path = "../src/scintilla_windows_render_basic.rs"]
mod scintilla_windows_render_basic;
#[path = "../src/scintilla_windows_render_creation.rs"]
mod scintilla_windows_render_creation;
#[path = "../src/scintilla_editor_clipboard.rs"]
mod scintilla_editor_clipboard;
#[path = "../src/scintilla_editor_wrapping.rs"]
mod scintilla_editor_wrapping;
#[path = "../src/scintilla_editor_paint.rs"]
mod scintilla_editor_paint;
#[path = "../src/scintilla_editor_search.rs"]
mod scintilla_editor_search;
#[path = "../src/scintilla_run_threads.rs"]
mod scintilla_run_threads;
#[path = "../src/scintilla_document_find_policy.rs"]
mod scintilla_document_find_policy;
#[path = "../src/scintilla_windows_caret.rs"]
mod scintilla_windows_caret;
#[path = "../src/scintilla_windows_cursor.rs"]
mod scintilla_windows_cursor;
#[path = "../src/scintilla_windows_bounds.rs"]
mod scintilla_windows_bounds;
#[path = "../src/scintilla_windows_codec.rs"]
mod scintilla_windows_codec;
#[path = "../src/scintilla_windows_fold.rs"]
mod scintilla_windows_fold;
#[path = "../src/scintilla_windows_com.rs"]
mod scintilla_windows_com;
#[path = "../src/scintilla_editor_viewport.rs"]
mod scintilla_editor_viewport;
#[path = "../src/scintilla_editor_policy_header.rs"]
mod scintilla_editor_policy_header;
#[path = "../src/scintilla_selection_text.rs"]
mod scintilla_selection_text;
#[path = "../src/scintilla_editor_transfer.rs"]
mod scintilla_editor_transfer;
#[path = "../src/scintilla_windows_ime_reconvert.rs"]
mod scintilla_windows_ime_reconvert;
#[path = "../src/scintilla_windows_im_context.rs"]
mod scintilla_windows_im_context;
#[path = "../src/scintilla_windows_runtime.rs"]
mod scintilla_windows_runtime;
#[path = "../src/scintilla_document_transform.rs"]
mod scintilla_document_transform;
#[path = "../src/scintilla_document_helpers.rs"]
mod scintilla_document_helpers;
#[path = "../src/scintilla_document_eol_controller.rs"]
mod scintilla_document_eol_controller;
#[path = "../src/scintilla_document_guards.rs"]
mod scintilla_document_guards;
#[path = "../src/scintilla_document_column_controller.rs"]
mod scintilla_document_column_controller;
#[path = "../src/scintilla_editor_mouse_move.rs"]
mod scintilla_editor_mouse_move;
#[path = "../src/scintilla_editor_legacy_full.rs"]
mod scintilla_editor_legacy_full;
#[path = "../src/scintilla_editor_helpers.rs"]
mod scintilla_editor_helpers;
#[path = "../src/scintilla_editor_dispatch.rs"]
mod scintilla_editor_dispatch;
#[path = "../src/scintilla_edit_view_foreground.rs"]
mod scintilla_edit_view_foreground;
#[path = "../src/scintilla_view_defaults.rs"]
mod scintilla_view_defaults;
#[path = "../src/scintilla_break_finder.rs"]
mod scintilla_break_finder;
#[path = "../src/scintilla_break_construct.rs"]
mod scintilla_break_construct;
#[path = "../src/scintilla_windows_input_tables.rs"]
mod scintilla_windows_input_tables;
#[path = "../src/scintilla_windows_ime_basic.rs"]
mod scintilla_windows_ime_basic;
#[path = "../src/scintilla_windows_ime_inline.rs"]
mod scintilla_windows_ime_inline;
#[path = "../src/scintilla_editor_pointer.rs"]
mod scintilla_editor_pointer;
#[path = "../src/scintilla_editor_mouse.rs"]
mod scintilla_editor_mouse;
#[path = "../src/scintilla_edit_view_print.rs"]
mod scintilla_edit_view_print;
#[path = "../src/scintilla_edit_view_eol.rs"]
mod scintilla_edit_view_eol;
#[path = "../src/scintilla_representation_storage.rs"]
mod scintilla_representation_storage;
#[path = "../src/scintilla_windows_text.rs"]
mod scintilla_windows_text;
#[path = "../src/scintilla_editor_character.rs"]
mod scintilla_editor_character;
#[path = "../src/scintilla_edit_view_indicators.rs"]
mod scintilla_edit_view_indicators;
#[path = "../src/scintilla_edit_view_paint.rs"]
mod scintilla_edit_view_paint;
#[path = "../src/scintilla_base_completion_start.rs"]
mod scintilla_base_completion_start;
#[path = "../src/scintilla_base_dispatch.rs"]
mod scintilla_base_dispatch;
#[path = "../src/scintilla_windows_drag.rs"]
mod scintilla_windows_drag;
#[path = "../src/scintilla_windows_drop_data.rs"]
mod scintilla_windows_drop_data;
#[path = "../src/scintilla_windows_clipboard.rs"]
mod scintilla_windows_clipboard;
#[path = "../src/scintilla_windows_paste.rs"]
mod scintilla_windows_paste;
#[path = "../src/scintilla_editor_input.rs"]
mod scintilla_editor_input;
#[path = "../src/scintilla_editor_indent.rs"]
mod scintilla_editor_indent;
#[path = "../src/scintilla_edit_view_carets.rs"]
mod scintilla_edit_view_carets;
#[path = "../src/scintilla_edit_view_eol_annotation.rs"]
mod scintilla_edit_view_eol_annotation;
#[path = "../src/scintilla_edit_view_fold_lines.rs"]
mod scintilla_edit_view_fold_lines;
#[path = "../src/scintilla_edit_view_indicator_rect.rs"]
mod scintilla_edit_view_indicator_rect;
#[path = "../src/scintilla_base_calltip.rs"]
mod scintilla_base_calltip;
#[path = "../src/scintilla_windows_scroll.rs"]
mod scintilla_windows_scroll;
#[path = "../src/scintilla_windows_formats.rs"]
mod scintilla_windows_formats;
#[path = "../src/scintilla_editor_rectangular.rs"]
mod scintilla_editor_rectangular;
#[path = "../src/scintilla_edit_view_annotation.rs"]
mod scintilla_edit_view_annotation;
#[path = "../src/scintilla_edit_view_block_caret.rs"]
mod scintilla_edit_view_block_caret;
#[path = "../src/scintilla_document_decode_policy.rs"]
mod scintilla_document_decode_policy;
#[path = "../src/scintilla_document_defaults.rs"]
mod scintilla_document_defaults;
#[path = "../src/scintilla_cell_types.rs"]
mod scintilla_cell_types;
#[path = "../src/scintilla_windows_policy.rs"]
mod scintilla_windows_policy;
#[path = "../src/scintilla_base_shell.rs"]
mod scintilla_base_shell;
#[path = "../src/scintilla_lex_state.rs"]
mod scintilla_lex_state;
#[path = "../src/scintilla_edit_view_selection_paint.rs"]
mod scintilla_edit_view_selection_paint;
#[path = "../src/scintilla_edit_view_line.rs"]
mod scintilla_edit_view_line;
#[path = "../src/scintilla_edit_view_guides.rs"]
mod scintilla_edit_view_guides;
#[path = "../src/scintilla_editor_caret.rs"]
mod scintilla_editor_caret;
#[path = "../src/scintilla_editor_selection_core.rs"]
mod scintilla_editor_selection_core;
#[path = "../src/scintilla_editor_positioning.rs"]
mod scintilla_editor_positioning;
#[path = "../src/scintilla_line_layout.rs"]
mod scintilla_line_layout;
#[path = "../src/scintilla_document_character_policy.rs"]
mod scintilla_document_character_policy;
#[path = "../src/scintilla_document_indent_control.rs"]
mod scintilla_document_indent_control;
#[path = "../src/scintilla_editor_scroll.rs"]
mod scintilla_editor_scroll;
#[path = "../src/scintilla_editor_navigation.rs"]
mod scintilla_editor_navigation;
#[path = "../src/scintilla_edit_view_decoration.rs"]
mod scintilla_edit_view_decoration;
#[path = "../src/scintilla_edit_view_background.rs"]
mod scintilla_edit_view_background;
#[path = "../src/scintilla_line_layout_cache.rs"]
mod scintilla_line_layout_cache;
#[path = "../src/scintilla_document_header.rs"]
mod scintilla_document_header;
#[path = "../src/scintilla_document_sequence.rs"]
mod scintilla_document_sequence;
#[path = "../src/scintilla_edit_view_fill.rs"]
mod scintilla_edit_view_fill;
#[path = "../src/scintilla_editor_commands.rs"]
mod scintilla_editor_commands;
#[path = "../src/native_regex_controller.rs"]
mod native_regex_controller;
#[path = "../src/boost_regex_engine.rs"]
mod boost_regex_engine;
#[path = "../src/scintilla_line_tabs.rs"]
mod scintilla_line_tabs;
#[path = "../src/scintilla_lex_interface.rs"]
mod scintilla_lex_interface;
#[path = "../src/scintilla_document_styling.rs"]
mod scintilla_document_styling;
#[path = "../src/scintilla_document_watchers.rs"]
mod scintilla_document_watchers;
#[path = "../src/scintilla_document_mutation.rs"]
mod scintilla_document_mutation;
#[path = "../src/scintilla_document_undo.rs"]
mod scintilla_document_undo;
#[path = "../src/scintilla_document_annotations.rs"]
mod scintilla_document_annotations;
#[path = "../src/scintilla_document_configuration.rs"]
mod scintilla_document_configuration;
#[path = "../src/scintilla_document_markers.rs"]
mod scintilla_document_markers;
#[path = "../src/scintilla_split_vector.rs"]
mod scintilla_split_vector;
#[path = "../src/scintilla_partitioning.rs"]
mod scintilla_partitioning;
#[path = "../src/scintilla_edit_view_state.rs"]
mod scintilla_edit_view_state;
#[path = "../src/scintilla_edit_view_hit.rs"]
mod scintilla_edit_view_hit;
#[path = "../src/scintilla_edit_view_measure.rs"]
mod scintilla_edit_view_measure;
#[path = "../src/scintilla_edit_view_layout.rs"]
mod scintilla_edit_view_layout;
#[path = "../src/scintilla_edit_view_styled.rs"]
mod scintilla_edit_view_styled;
#[path = "../src/lexer_catalogue.rs"]
mod lexer_catalogue;
#[path = "../src/lexlib/mod.rs"]
mod lexlib;

#[test]
fn native_base_extra_batch4_matches_original() { assert!(unsafe { notex_compare_base_extra_reference() }); }
#[test]
fn native_line_tabs_batch4_matches_original() { assert!(unsafe { notex_compare_line_tabs_reference() }); }
#[test]
fn native_lex_interface_batch4_matches_original() { assert!(unsafe { notex_compare_lex_interface_reference() }); }
#[test]
fn native_document_styling_batch4_matches_original() { assert!(unsafe { notex_compare_document_styling_reference() }); }
#[test]
fn native_document_watchers_batch4_matches_original() { assert!(unsafe { notex_compare_document_watchers_reference() }); }
#[test]
fn native_document_mutation_batch4_matches_original() { assert!(unsafe { notex_compare_document_mutation_reference() }); }
#[test]
fn native_document_undo_batch4_matches_original() { assert!(unsafe { notex_compare_document_undo_reference() }); }
#[test]
fn native_document_annotations_batch4_matches_original() { assert!(unsafe { notex_compare_document_annotations_reference() }); }
#[test]
fn native_document_configuration_batch4_matches_original() { assert!(unsafe { notex_compare_document_configuration_reference() }); }
#[test]
fn native_document_markers_batch4_matches_original() { assert!(unsafe { notex_compare_document_markers_reference() }); }
#[test]
fn native_split_vector_batch4_matches_original() { assert!(unsafe { notex_compare_split_vector_reference() }); }
#[test]
fn native_partitioning_batch4_matches_original() { assert!(unsafe { notex_compare_partitioning_reference() }); }
#[test]
fn native_edit_view_state_batch4_matches_original() { assert!(unsafe { notex_compare_edit_view_state_reference() }); }
#[test]
fn native_edit_view_hit_batch4_matches_original() { assert!(unsafe { notex_compare_edit_view_hit_reference() }); }
#[test]
fn native_edit_view_measure_batch4_matches_original() { assert!(unsafe { notex_compare_edit_view_measure_reference() }); }
#[test]
fn native_edit_view_layout_batch4_matches_original() { assert!(unsafe { notex_compare_edit_view_layout_reference() }); }
#[test]
fn native_container_run_styles_batch4_matches_original() { assert!(unsafe { notex_compare_container_run_styles_reference() }); }

#[test]
fn native_edit_view_styled_matches_original() {
    assert!(unsafe { notex_compare_edit_view_styled_reference() });
}

#[test]
fn native_line_layout_cache_batch5_matches_original() { assert!(unsafe { notex_compare_line_layout_cache_reference() }); }
#[test]
fn native_document_ranges_batch5_matches_original() { assert!(unsafe { notex_compare_document_ranges_reference() }); }
#[test]
fn native_document_sequence_batch5_matches_original() { assert!(unsafe { notex_compare_document_sequence_reference() }); }
#[test]
fn native_edit_view_fill_batch5_matches_original() { assert!(unsafe { notex_compare_edit_view_fill_reference() }); }
#[test]
fn native_editor_commands_batch5_matches_original() { assert!(unsafe { notex_compare_editor_commands_reference() }); }
#[test]
fn native_regex_controller_batch5_matches_original() { assert!(unsafe { notex_compare_regex_controller_reference() }); }

#[test]
fn native_line_layout_batch6_matches_original() { assert!(unsafe { notex_compare_line_layout_reference() }); }
#[test]
fn native_document_character_policy_batch6_matches_original() { assert!(unsafe { notex_compare_document_character_policy_reference() }); }
#[test]
fn native_document_indent_control_batch6_matches_original() { assert!(unsafe { notex_compare_document_indent_control_reference() }); }
#[test]
fn native_editor_scroll_batch6_matches_original() { assert!(unsafe { notex_compare_editor_scroll_reference() }); }
#[test]
fn native_editor_navigation_batch6_matches_original() { assert!(unsafe { notex_compare_editor_navigation_reference() }); }
#[test]
fn native_edit_view_decoration_batch6_matches_original() { assert!(unsafe { notex_compare_edit_view_decoration_reference() }); }
#[test]
fn native_edit_view_background_batch6_matches_original() { assert!(unsafe { notex_compare_edit_view_background_reference() }); }

#[test]
fn native_document_decode_policy_batch7_matches_original() { assert!(unsafe { notex_compare_document_decode_policy_reference() }); }
#[test]
fn native_document_defaults_batch7_matches_original() { assert!(unsafe { notex_compare_document_defaults_reference() }); }
#[test]
fn native_cell_types_batch7_matches_original() { assert!(unsafe { notex_compare_cell_types_reference() }); }
#[test]
fn native_windows_policy_batch7_matches_original() { assert!(unsafe { notex_compare_windows_policy_reference() }); }
#[test]
fn native_base_shell_batch7_matches_original() { assert!(unsafe { notex_compare_base_shell_reference() }); }
#[test]
fn native_lex_state_batch7_matches_original() { assert!(unsafe { notex_compare_lex_state_reference() }); }
#[test]
fn native_edit_view_selection_paint_batch7_matches_original() { assert!(unsafe { notex_compare_edit_view_selection_paint_reference() }); }
#[test]
fn native_edit_view_line_batch7_matches_original() { assert!(unsafe { notex_compare_edit_view_line_reference() }); }
#[test]
fn native_edit_view_guides_batch7_matches_original() { assert!(unsafe { notex_compare_edit_view_guides_reference() }); }
#[test]
fn native_editor_caret_batch7_matches_original() { assert!(unsafe { notex_compare_editor_caret_reference() }); }
#[test]
fn native_editor_selection_core_batch7_matches_original() { assert!(unsafe { notex_compare_editor_selection_core_reference() }); }
#[test]
fn native_editor_positioning_batch7_matches_original() { assert!(unsafe { notex_compare_editor_positioning_reference() }); }

#[test]
fn native_base_calltip_batch8_matches_original() { assert!(unsafe { notex_compare_base_calltip_reference() }); }
#[test]
fn native_windows_scroll_batch8_matches_original() { assert!(unsafe { notex_compare_windows_scroll_reference() }); }
#[test]
fn native_windows_formats_batch8_matches_original() { assert!(unsafe { notex_compare_windows_formats_reference() }); }
#[test]
fn native_editor_rectangular_batch8_matches_original() { assert!(unsafe { notex_compare_editor_rectangular_reference() }); }
#[test]
fn native_edit_view_annotation_batch8_matches_original() { assert!(unsafe { notex_compare_edit_view_annotation_reference() }); }
#[test]
fn native_edit_view_block_caret_batch8_matches_original() { assert!(unsafe { notex_compare_edit_view_block_caret_reference() }); }

#[test]
fn native_base_completion_start_batch9_matches_original() { assert!(unsafe { notex_compare_base_completion_start_reference() }); }
#[test]
fn native_base_dispatch_batch9_matches_original() { assert!(unsafe { notex_compare_base_dispatch_reference() }); }
#[test]
fn native_windows_drag_batch9_matches_original() { assert!(unsafe { notex_compare_windows_drag_reference() }); }
#[test]
fn native_windows_drop_data_batch9_matches_original() { assert!(unsafe { notex_compare_windows_drop_data_reference() }); }
#[test]
fn native_windows_clipboard_batch9_matches_original() { assert!(unsafe { notex_compare_windows_clipboard_reference() }); }
#[test]
fn native_windows_paste_batch9_matches_original() { assert!(unsafe { notex_compare_windows_paste_reference() }); }
#[test]
fn native_editor_input_batch9_matches_original() { assert!(unsafe { notex_compare_editor_input_reference() }); }
#[test]
fn native_editor_indent_batch9_matches_original() { assert!(unsafe { notex_compare_editor_indent_reference() }); }
#[test]
fn native_edit_view_carets_batch9_matches_original() { assert!(unsafe { notex_compare_edit_view_carets_reference() }); }
#[test]
fn native_edit_view_eol_annotation_batch9_matches_original() { assert!(unsafe { notex_compare_edit_view_eol_annotation_reference() }); }
#[test]
fn native_edit_view_fold_lines_batch9_matches_original() { assert!(unsafe { notex_compare_edit_view_fold_lines_reference() }); }
#[test]
fn native_edit_view_indicator_rect_batch9_matches_original() { assert!(unsafe { notex_compare_edit_view_indicator_rect_reference() }); }

#[test]
fn native_representation_storage_batch10_matches_original() { assert!(unsafe { notex_compare_representation_storage_reference() }); }
#[test]
fn native_windows_text_batch10_matches_original() { assert!(unsafe { notex_compare_windows_text_reference() }); }
#[test]
fn native_editor_character_batch10_matches_original() { assert!(unsafe { notex_compare_editor_character_reference() }); }
#[test]
fn native_edit_view_indicators_batch10_matches_original() { assert!(unsafe { notex_compare_edit_view_indicators_reference() }); }
#[test]
fn native_edit_view_paint_batch10_matches_original() { assert!(unsafe { notex_compare_edit_view_paint_reference() }); }
#[test]
fn native_editor_sort_batch10_matches_original() { assert!(unsafe { notex_compare_editor_sort_reference() }); }

#[test]
fn native_break_finder_batch11_matches_original() { assert!(unsafe { notex_compare_break_finder_reference() }); }
#[test]
fn native_break_construct_batch11_matches_original() { assert!(unsafe { notex_compare_break_construct_reference() }); }
#[test]
fn native_windows_input_tables_batch11_matches_original() { assert!(unsafe { notex_compare_windows_input_tables_reference() }); }
#[test]
fn native_windows_ime_basic_batch11_matches_original() { assert!(unsafe { notex_compare_windows_ime_basic_reference() }); }
#[test]
fn native_windows_ime_inline_batch11_matches_original() { assert!(unsafe { notex_compare_windows_ime_inline_reference() }); }
#[test]
fn native_editor_pointer_batch11_matches_original() { assert!(unsafe { notex_compare_editor_pointer_reference() }); }
#[test]
fn native_editor_mouse_batch11_matches_original() { assert!(unsafe { notex_compare_editor_mouse_reference() }); }
#[test]
fn native_edit_view_print_batch11_matches_original() { assert!(unsafe { notex_compare_edit_view_print_reference() }); }
#[test]
fn native_edit_view_eol_batch11_matches_original() { assert!(unsafe { notex_compare_edit_view_eol_reference() }); }

#[test]
fn native_windows_ime_reconvert_batch12_matches_original() { assert!(unsafe { notex_compare_windows_ime_reconvert_reference() }); }
#[test]
fn native_windows_im_context_batch12_matches_original() { assert!(unsafe { notex_compare_windows_im_context_reference() }); }
#[test]
fn native_windows_runtime_batch12_matches_original() { assert!(unsafe { notex_compare_windows_runtime_reference() }); }
#[test]
fn native_document_transform_batch12_matches_original() { assert!(unsafe { notex_compare_document_transform_reference() }); }
#[test]
fn native_document_helpers_batch12_matches_original() { assert!(unsafe { notex_compare_document_helpers_reference() }); }
#[test]
fn native_document_eol_controller_batch12_matches_original() { assert!(unsafe { notex_compare_document_eol_controller_reference() }); }
#[test]
fn native_document_guards_batch12_matches_original() { assert!(unsafe { notex_compare_document_guards_reference() }); }
#[test]
fn native_document_column_controller_batch12_matches_original() { assert!(unsafe { notex_compare_document_column_controller_reference() }); }
#[test]
fn native_editor_mouse_move_batch12_matches_original() { assert!(unsafe { notex_compare_editor_mouse_move_reference() }); }
#[test]
fn native_editor_legacy_full_batch12_matches_original() { assert!(unsafe { notex_compare_editor_legacy_full_reference() }); }
#[test]
fn native_editor_helpers_batch12_matches_original() { assert!(unsafe { notex_compare_editor_helpers_reference() }); }
#[test]
fn native_editor_dispatch_batch12_matches_original() { assert!(unsafe { notex_compare_editor_dispatch_reference() }); }
#[test]
fn native_edit_view_foreground_batch12_matches_original() { assert!(unsafe { notex_compare_edit_view_foreground_reference() }); }
#[test]
fn native_view_defaults_batch12_matches_original() { assert!(unsafe { notex_compare_view_defaults_reference() }); }

#[test]
fn native_run_threads_batch13_matches_original() { assert!(unsafe { notex_compare_run_threads_reference() }); }
#[test]
fn native_document_find_policy_batch13_matches_original() { assert!(unsafe { notex_compare_document_find_policy_reference() }); }
#[test]
fn native_windows_caret_batch13_matches_original() { assert!(unsafe { notex_compare_windows_caret_reference() }); }
#[test]
fn native_windows_cursor_batch13_matches_original() { assert!(unsafe { notex_compare_windows_cursor_reference() }); }
#[test]
fn native_windows_bounds_batch13_matches_original() { assert!(unsafe { notex_compare_windows_bounds_reference() }); }
#[test]
fn native_windows_codec_batch13_matches_original() { assert!(unsafe { notex_compare_windows_codec_reference() }); }
#[test]
fn native_windows_fold_batch13_matches_original() { assert!(unsafe { notex_compare_windows_fold_reference() }); }
#[test]
fn native_windows_com_batch13_matches_original() { assert!(unsafe { notex_compare_windows_com_reference() }); }
#[test]
fn native_editor_viewport_batch13_matches_original() { assert!(unsafe { notex_compare_editor_viewport_reference() }); }
#[test]
fn native_editor_policy_header_batch13_matches_original() { assert!(unsafe { notex_compare_editor_policy_header_reference() }); }
#[test]
fn native_selection_text_batch13_matches_original() { assert!(unsafe { notex_compare_selection_text_reference() }); }
#[test]
fn native_editor_transfer_batch13_matches_original() { assert!(unsafe { notex_compare_editor_transfer_reference() }); }

#[test]
fn native_windows_wheel_batch14_matches_original() { assert!(unsafe { notex_compare_windows_wheel_reference() }); }
#[test]
fn native_windows_message_lifecycle_batch14_matches_original() { assert!(unsafe { notex_compare_windows_message_lifecycle_reference() }); }
#[test]
fn native_windows_message_edit_batch14_matches_original() { assert!(unsafe { notex_compare_windows_message_edit_reference() }); }
#[test]
fn native_windows_message_key_batch14_matches_original() { assert!(unsafe { notex_compare_windows_message_key_reference() }); }
#[test]
fn native_windows_message_mouse_batch14_matches_original() { assert!(unsafe { notex_compare_windows_message_mouse_reference() }); }
#[test]
fn native_windows_render_basic_batch14_matches_original() { assert!(unsafe { notex_compare_windows_render_basic_reference() }); }
#[test]
fn native_windows_render_creation_batch14_matches_original() { assert!(unsafe { notex_compare_windows_render_creation_reference() }); }
#[test]
fn native_editor_clipboard_batch14_matches_original() { assert!(unsafe { notex_compare_editor_clipboard_reference() }); }
#[test]
fn native_editor_wrapping_batch14_matches_original() { assert!(unsafe { notex_compare_editor_wrapping_reference() }); }
#[test]
fn native_editor_paint_batch14_matches_original() { assert!(unsafe { notex_compare_editor_paint_reference() }); }
#[test]
fn native_editor_search_batch14_matches_original() { assert!(unsafe { notex_compare_editor_search_reference() }); }

#[test]
fn native_windows_message_sci_batch15_matches_original() { assert!(unsafe { notex_compare_windows_message_sci_reference() }); }
#[test]
fn native_windows_wnd_proc_batch15_matches_original() { assert!(unsafe { notex_compare_windows_wnd_proc_reference() }); }
#[test]
fn native_windows_thunks_batch15_matches_original() { assert!(unsafe { notex_compare_windows_thunks_reference() }); }
#[test]
fn native_windows_paint_batch15_matches_original() { assert!(unsafe { notex_compare_windows_paint_reference() }); }
#[test]
fn native_editor_style_messages_batch15_matches_original() { assert!(unsafe { notex_compare_editor_style_messages_reference() }); }
#[test]
fn native_editor_styling_batch15_matches_original() { assert!(unsafe { notex_compare_editor_styling_reference() }); }
#[test]
fn native_editor_replace_batch15_matches_original() { assert!(unsafe { notex_compare_editor_replace_reference() }); }
#[test]
fn native_editor_history_batch15_matches_original() { assert!(unsafe { notex_compare_editor_history_reference() }); }
#[test]
fn native_editor_selection_messages_batch15_matches_original() { assert!(unsafe { notex_compare_editor_selection_messages_reference() }); }

#[test]
fn native_windows_shell_batch16_matches_original() { assert!(unsafe { notex_compare_windows_shell_reference() }); }
#[test]
fn native_windows_leaf_batch16_matches_original() { assert!(unsafe { notex_compare_windows_leaf_reference() }); }
#[test]
fn native_windows_hanja_batch16_matches_original() { assert!(unsafe { notex_compare_windows_hanja_reference() }); }
#[test]
fn native_windows_render_lifecycle_batch16_matches_original() { assert!(unsafe { notex_compare_windows_render_lifecycle_reference() }); }
#[test]
fn native_windows_render_params_batch16_matches_original() { assert!(unsafe { notex_compare_windows_render_params_reference() }); }
#[test]
fn native_editor_text_io_batch16_matches_original() { assert!(unsafe { notex_compare_editor_text_io_reference() }); }
#[test]
fn native_editor_folding_batch16_matches_original() { assert!(unsafe { notex_compare_editor_folding_reference() }); }
#[test]
fn native_editor_surface_geometry_batch16_matches_original() { assert!(unsafe { notex_compare_editor_surface_geometry_reference() }); }
#[test]
fn native_editor_visibility_batch16_matches_original() { assert!(unsafe { notex_compare_editor_visibility_reference() }); }
#[test]
fn native_editor_caret_view_batch16_matches_original() { assert!(unsafe { notex_compare_editor_caret_view_reference() }); }
#[test]
fn native_editor_document_swap_batch16_matches_original() { assert!(unsafe { notex_compare_editor_document_swap_reference() }); }
#[test]
fn native_editor_results_batch16_matches_original() { assert!(unsafe { notex_compare_editor_results_reference() }); }

#[test]
fn native_editor_defaults_batch17_matches_original() { assert!(unsafe { notex_compare_editor_defaults_reference() }); }
#[test]
fn native_editor_hover_batch17_matches_original() { assert!(unsafe { notex_compare_editor_hover_reference() }); }
#[test]
fn native_editor_notifications_batch17_matches_original() { assert!(unsafe { notex_compare_editor_notifications_reference() }); }
#[test]
fn native_editor_modified_batch17_matches_original() { assert!(unsafe { notex_compare_editor_modified_reference() }); }
#[test]
fn native_selection_header_batch17_matches_original() { assert!(unsafe { notex_compare_selection_header_reference() }); }
#[test]
fn native_editor_remaining_state_batch17_matches_original() { assert!(unsafe { notex_compare_editor_remaining_state_reference() }); }
#[test]
fn native_indicator_header_batch17_matches_original() { assert!(unsafe { notex_compare_indicator_header_reference() }); }
#[test]
fn native_windows_surface_header_batch17_matches_original() { assert!(unsafe { notex_compare_windows_surface_header_reference() }); }
#[test]
fn native_windows_gdi_state_batch17_matches_original() { assert!(unsafe { notex_compare_windows_gdi_state_reference() }); }

#[test]
fn native_sparse_vector_batch18_matches_original() { assert!(unsafe { notex_compare_sparse_vector_reference() }); }
#[test]
fn native_elapsed_period_batch18_matches_original() { assert!(unsafe { notex_compare_elapsed_period_reference() }); }
#[test]
fn native_core_character_headers_batch18_matches_original() { assert!(unsafe { notex_compare_core_character_headers_reference() }); }
#[test]
fn native_listbox_items_batch18_matches_original() { assert!(unsafe { notex_compare_listbox_items_reference() }); }
#[test]
fn native_listbox_geometry_batch18_matches_original() { assert!(unsafe { notex_compare_listbox_geometry_reference() }); }
#[test]
fn native_listbox_measure_batch18_matches_original() { assert!(unsafe { notex_compare_listbox_measure_reference() }); }
#[test]
fn native_listbox_draw_batch18_matches_original() { assert!(unsafe { notex_compare_listbox_draw_reference() }); }
#[test]
fn native_listbox_window_batch18_matches_original() { assert!(unsafe { notex_compare_listbox_window_reference() }); }
#[test]
fn native_windows_gdi_text_batch18_matches_original() { assert!(unsafe { notex_compare_windows_gdi_text_reference() }); }
#[test]
fn native_windows_platform_dpi_batch18_matches_original() { assert!(unsafe { notex_compare_windows_platform_dpi_reference() }); }

#[test]
fn native_small_state_headers_batch19_matches_original() { assert!(unsafe { notex_compare_small_state_headers_reference() }); }
#[test]
fn native_call_tip_control_batch19_matches_original() { assert!(unsafe { notex_compare_call_tip_control_reference() }); }
#[test]
fn native_style_font_defaults_batch19_matches_original() { assert!(unsafe { notex_compare_style_font_defaults_reference() }); }
#[test]
fn native_scaled_vector_control_batch19_matches_original() { assert!(unsafe { notex_compare_scaled_vector_control_reference() }); }
#[test]
fn native_adapter_selectors_batch19_matches_original() { assert!(unsafe { notex_compare_adapter_selectors_reference() }); }
#[test]
fn native_change_stack_control_batch19_matches_original() { assert!(unsafe { notex_compare_change_stack_control_reference() }); }
#[test]
fn native_annotations_controller_batch19_matches_original() { assert!(unsafe { notex_compare_annotations_controller_reference() }); }
#[test]
fn native_autocomplete_controller_batch19_matches_original() { assert!(unsafe { notex_compare_autocomplete_controller_reference() }); }
#[test]
fn native_listbox_lifecycle_batch19_matches_original() { assert!(unsafe { notex_compare_listbox_lifecycle_reference() }); }
#[test]
fn native_windows_gdi_draw_batch19_matches_original() { assert_eq!(unsafe { notex_compare_windows_gdi_draw_reference() }, 0); }
#[test]
fn native_windows_d2d_state_batch19_matches_original() { assert_eq!(unsafe { notex_compare_windows_d2d_state_reference() }, 0); }
#[test]
fn native_windows_d2d_draw_batch19_matches_original() { assert_eq!(unsafe { notex_compare_windows_d2d_draw_reference() }, 0); }
#[test]
fn native_windows_platform_resources_batch19_matches_original() { assert!(unsafe { notex_compare_windows_platform_resources_reference() }); }
#[test]
fn native_windows_platform_geometry_batch19_matches_original() { assert!(unsafe { notex_compare_windows_platform_geometry_reference() }); }

#[test]
fn native_change_log_control_batch20_matches_original() { assert!(unsafe { notex_compare_change_log_control_reference() }); }
#[test]
fn native_change_log_sequence_batch20_matches_original() { assert!(unsafe { notex_compare_change_log_sequence_reference() }); }
#[test]
fn native_images_controller_batch20_matches_original() { assert!(unsafe { notex_compare_images_controller_reference() }); }
#[test]
fn native_unicode_trim_control_batch20_matches_original() { assert!(unsafe { notex_compare_unicode_trim_control_reference() }); }
#[test]
fn native_storage_adapter_control_batch20_matches_original() { assert!(unsafe { notex_compare_storage_adapter_control_reference() }); }
#[test]
fn native_line_storage_control_batch20_matches_original() { assert!(unsafe { notex_compare_line_storage_control_reference() }); }
#[test]
fn native_undo_append_control_batch20_matches_original() { assert!(unsafe { notex_compare_undo_append_control_reference() }); }
#[test]
fn native_windows_d2d_bitmap_batch20_matches_original() { assert_eq!(unsafe { notex_compare_windows_d2d_bitmap_reference() }, 0); }
#[test]
fn native_windows_d2d_text_batch20_matches_original() { assert_eq!(unsafe { notex_compare_windows_d2d_text_reference() }, 0); }
#[test]
fn native_windows_d2d_clusters_batch20_matches_original() { assert_eq!(unsafe { notex_compare_windows_d2d_clusters_reference() }, 0); }
#[test]
fn native_windows_d2d_font_batch20_matches_original() { assert_eq!(unsafe { notex_compare_windows_d2d_font_reference() }, 0); }
#[test]
fn native_windows_d2d_blob_batch20_matches_original() { assert_eq!(unsafe { notex_compare_windows_d2d_blob_reference() }, 0); }
#[test]
fn native_windows_d2d_layout_batch20_matches_original() { assert_eq!(unsafe { notex_compare_windows_d2d_layout_reference() }, 0); }
#[test]
fn native_geometry_header_batch20_matches_original() { assert!(unsafe { notex_compare_geometry_header_reference() }); }
#[test]
fn native_windows_platform_cursor_batch20_matches_original() { assert!(unsafe { notex_compare_windows_platform_cursor_reference() }); }
#[test]
fn native_windows_cursor_policy_batch20_matches_original() { assert!(unsafe { notex_compare_windows_cursor_policy_reference() }); }
#[test]
fn native_editor_ensure_visible_batch20_matches_original() { assert!(unsafe { notex_compare_editor_ensure_visible_reference() }); }
#[test]
fn native_lexer_adapter_policy_batch20_matches_original() { assert!(unsafe { notex_compare_lexer_adapter_policy_reference() }); }
#[test]
fn native_cpp_adapter_policy_batch20_matches_original() { assert!(unsafe { notex_compare_cpp_adapter_policy_reference() }); }

#[test]
fn native_loader_cache_control_batch20_matches_original() { assert!(unsafe { notex_compare_loader_cache_control_reference() }); }
#[test]
fn native_document_boundary_control_batch21_matches_original() { assert!(unsafe { notex_compare_document_boundary_control_reference() }); }
#[test]
fn native_run_adapter_control_batch21_matches_original() { assert!(unsafe { notex_compare_run_adapter_control_reference() }); }
#[test]
fn native_per_line_markers_batch21_matches_original() { assert!(unsafe { notex_compare_per_line_markers_reference() }); }
#[test]
fn native_per_line_int_control_batch21_matches_original() { assert!(unsafe { notex_compare_per_line_int_control_reference() }); }
#[test]
fn native_per_line_annotation_control_batch21_matches_original() { assert!(unsafe { notex_compare_per_line_annotation_control_reference() }); }
#[test]
fn native_windows_d2d_global_batch21_matches_original() { assert_eq!(unsafe { notex_compare_windows_d2d_global_reference() }, 0); }
#[test]
fn native_windows_d2d_loader_batch21_matches_original() { assert_eq!(unsafe { notex_compare_windows_d2d_loader_reference() }, 0); }
#[test]
fn native_undo_remaining_batch21_matches_original() { assert_eq!(unsafe { notex_compare_undo_remaining_reference() }, 0); }
#[test]
fn native_marker_drawing_batch21_matches_original() { assert!(unsafe { notex_compare_marker_drawing_reference() }); }
#[test]
fn native_engine_defaults_batch21_matches_original() { assert!(unsafe { notex_compare_engine_defaults_reference() }); }
#[test]
fn native_engine_pointer_batch21_matches_original() { assert!(unsafe { notex_compare_engine_pointer_reference() }); }
#[test]
fn native_engine_selectors_batch21_matches_original() { assert!(unsafe { notex_compare_engine_selectors_reference() }); }
#[test]
fn native_lexer_inline_batch21_matches_original() { assert!(unsafe { notex_compare_lexer_inline_reference() }); }
#[test]
fn native_lexer_base_controller_batch21_matches_original() { assert!(unsafe { notex_compare_lexer_base_controller_reference() }); }
#[test]
fn native_view_constructor_batch21_matches_original() { assert!(unsafe { notex_compare_view_constructor_reference() }); }
#[test]
fn native_position_residual_batch21_matches_original() { assert!(unsafe { notex_compare_position_residual_reference() }); }
#[test]
fn native_document_small_batch21_matches_original() { assert!(unsafe { notex_compare_document_small_reference() }); }
#[test]
fn native_selection_defaults_batch21_matches_original() { assert!(unsafe { notex_compare_selection_defaults_reference() }); }
#[test]
fn native_lexer_keyword_extra_batch21_matches_original() { assert!(unsafe { notex_compare_lexer_keyword_extra_reference() }); }

#[test]
fn native_wrap_adapter_batch22_matches_original(){assert!(unsafe { notex_compare_wrap_adapter_reference() });}
#[test]
fn native_lexer_span_batch22_matches_original(){assert!(unsafe { notex_compare_lexer_span_reference() });}
#[test]
fn native_lexer_tail_batch22_matches_original(){assert!(unsafe { notex_compare_lexer_tail_reference() });}
#[test]
fn native_lexer_front_batch22_matches_original(){assert!(unsafe { notex_compare_lexer_front_reference() });}
#[test]
fn native_lexer_front_helpers_batch22_matches_original(){assert!(unsafe { notex_compare_lexer_front_helpers_reference() });}
#[test]
fn native_lexer_derived_properties_batch22_matches_original(){assert_eq!(unsafe { notex_compare_lexer_derived_properties_reference() }, 0);}
#[test]
fn native_lexer_getter_batch22_matches_original(){assert!(unsafe { notex_compare_lexer_getter_reference() });}
#[test]
fn native_lexer_metadata_extras_batch22_matches_original(){assert_eq!(unsafe { notex_compare_lexer_metadata_extras_reference() }, 0);}
#[test]
fn native_lexer_support_remaining_batch22_matches_original(){assert_eq!(unsafe { notex_compare_lexer_support_remaining_reference() }, 0);}
#[test]
fn native_lexer_substyles_control_batch22_matches_original(){assert_eq!(unsafe { notex_compare_lexer_substyles_control_reference() }, 0);}
#[test]
fn native_lexer_front_defaults_batch22_matches_original(){assert!(unsafe { notex_compare_lexer_front_defaults_reference() });}

#[test]
fn native_lexer_sparse_control_batch23_matches_original(){assert_eq!(unsafe { notex_compare_lexer_sparse_control_reference() }, 0);}
#[test]
fn native_lexer_constructor_extras_batch23_matches_original(){assert_eq!(unsafe { notex_compare_lexer_constructor_extras_reference() }, 0);}
#[test]
fn native_lexer_initial_style_batch23_matches_original(){assert!(unsafe { notex_compare_lexer_initial_style_reference() });}
#[test]
fn native_document_count_stream_batch23_matches_original(){assert_eq!(unsafe { notex_compare_document_count_stream_reference() }, 0);}
#[test]
fn native_editor_dispatch_math_batch23_matches_original(){assert_eq!(unsafe { notex_compare_editor_dispatch_math_reference() }, 0);}

#[test]
fn native_cell_position_residual_batch23_matches_original(){assert!(unsafe { notex_compare_cell_position_residual_reference() });}
#[test]
fn native_document_last_child_control_batch23_matches_original(){assert_eq!(unsafe { notex_compare_document_last_child_control_reference() },0);}

#[test]
fn lexer_base_module_and_catalogue_match_original() {
    assert!(unsafe { notex_compare_lexer_base_reference() });
}

#[test]
fn lexer_document_access_and_cursor_match_original() {
    assert!(unsafe { notex_compare_lexer_access_reference() });
}

#[test]
fn lexer_option_registration_and_updates_match_original() {
    assert!(unsafe { notex_compare_lexer_options_reference() });
}

#[test]
fn lexer_character_sets_match_original() {
    assert!(unsafe { notex_compare_character_set_reference() });
}

#[test]
fn lexer_shared_headers_match_original() {
    assert!(unsafe { notex_compare_lexer_shared_reference() });
}

#[test]
fn regex_iterator_and_search_policy_match_original() {
    assert!(unsafe { notex_compare_regex_policy_reference() });
}

#[test]
fn cell_style_mutation_and_gap_split_match_original() {
    assert!(unsafe { notex_compare_cell_styles_reference() });
}

#[test]
fn native_line_start_index_matches_original() { assert!(unsafe { notex_compare_line_index_reference() }); }
#[test]
fn native_line_vector_matches_original() { assert!(unsafe { notex_compare_line_vector_reference() }); }
#[test]
fn native_cell_edit_sequence_matches_original() { assert!(unsafe { notex_compare_cell_edit_reference() }); }
#[test]
fn native_edit_model_matches_original() { assert!(unsafe { notex_compare_edit_model_reference() }); }
#[test]
fn native_unique_string_matches_original() { assert!(unsafe { notex_compare_unique_string_reference() }); }
#[test]
fn native_key_map_matches_original() { assert!(unsafe { notex_compare_key_map_reference() }); }
#[test]
fn native_regex_replacement_format_matches_original() { assert!(unsafe { notex_compare_regex_format_reference() }); }

#[test]
fn native_view_style_matches_original() { assert!(unsafe { notex_compare_view_style_reference() }); }
#[test]
fn native_margin_view_matches_original() { assert!(unsafe { notex_compare_margin_view_reference() }); }
#[test]
fn native_cell_history_matches_original() { assert!(unsafe { notex_compare_cell_history_reference() }); }
#[test]
fn native_cell_measurement_matches_original() { assert!(unsafe { notex_compare_cell_measure_reference() }); }
#[test]
fn native_cell_basic_edits_match_original() { assert!(unsafe { notex_compare_cell_basic_reference() }); }
#[test]
fn native_cell_controls_match_original() { assert!(unsafe { notex_compare_cell_control_reference() }); }
#[test]
fn native_cell_style_application_matches_original() { assert!(unsafe { notex_compare_cell_style_apply_reference() }); }
#[test]
fn native_document_brace_style_matches_original() { assert!(unsafe { notex_compare_document_brace_reference() }); }
#[test]
fn native_document_clock_matches_original() { assert!(unsafe { notex_compare_document_clock_reference() }); }
#[test]
fn native_base_input_policy_matches_original() { assert!(unsafe { notex_compare_base_policy_reference() }); }

#[test]
fn lexilla_property_and_string_helpers_match_original() {
    assert!(unsafe { notex_compare_lexilla_support_reference() });
}

#[test]
fn lexilla_word_list_matches_original() {
    assert!(unsafe { notex_compare_lexilla_word_list_reference() });
}

// Link the Rust callbacks used by the same native catalogue as the app.
#[path = "../src/a68k_lexer.rs"]
mod a68k_lexer;
#[path = "../src/ada_lexer.rs"]
mod ada_lexer;
#[path = "../src/apdl_lexer.rs"]
mod apdl_lexer;
#[path = "../src/asn1_lexer.rs"]
mod asn1_lexer;
#[path = "../src/asy_lexer.rs"]
mod asy_lexer;
#[path = "../src/ave_lexer.rs"]
mod ave_lexer;
#[path = "../src/avs_lexer.rs"]
mod avs_lexer;
#[path = "../src/batch_lexer.rs"]
mod batch_lexer;
#[path = "../src/bibtex_lexer.rs"]
mod bibtex_lexer;
#[path = "../src/bullant_lexer.rs"]
mod bullant_lexer;
#[path = "../src/cil_lexer.rs"]
mod cil_lexer;
#[path = "../src/cmake_lexer.rs"]
mod cmake_lexer;
#[path = "../src/conf_lexer.rs"]
mod conf_lexer;
#[path = "../src/cpp_lexer.rs"]
mod cpp_lexer;
#[path = "../src/crontab_lexer.rs"]
mod crontab_lexer;
#[path = "../src/csound_lexer.rs"]
mod csound_lexer;
#[path = "../src/diff_lexer.rs"]
mod diff_lexer;
#[path = "../src/dmap_lexer.rs"]
mod dmap_lexer;
#[path = "../src/dmis_lexer.rs"]
mod dmis_lexer;
#[path = "../src/edifact_lexer.rs"]
mod edifact_lexer;
#[path = "../src/eiffel_lexer.rs"]
mod eiffel_lexer;
#[path = "../src/escript_lexer.rs"]
mod escript_lexer;
#[path = "../src/flagship_lexer.rs"]
mod flagship_lexer;
#[path = "../src/forth_lexer.rs"]
mod forth_lexer;
#[path = "../src/gap_lexer.rs"]
mod gap_lexer;
#[path = "../src/gui4cli_lexer.rs"]
mod gui4cli_lexer;
#[path = "../src/html_lexer.rs"]
mod html_lexer;
#[path = "../src/inno_lexer.rs"]
mod inno_lexer;
#[path = "../src/json_lexer.rs"]
mod json_lexer;
#[path = "../src/kix_lexer.rs"]
mod kix_lexer;
#[path = "../src/lisp_lexer.rs"]
mod lisp_lexer;
#[path = "../src/lot_lexer.rs"]
mod lot_lexer;
#[path = "../src/lout_lexer.rs"]
mod lout_lexer;
#[path = "../src/make_lexer.rs"]
mod make_lexer;
#[path = "../src/maxima_lexer.rs"]
mod maxima_lexer;
#[path = "../src/metapost_lexer.rs"]
mod metapost_lexer;
#[path = "../src/mmixal_lexer.rs"]
mod mmixal_lexer;
#[path = "../src/mssql_lexer.rs"]
mod mssql_lexer;
#[path = "../src/opal_lexer.rs"]
mod opal_lexer;
#[path = "../src/plain_lexer.rs"]
mod plain_lexer;
#[path = "../src/plm_lexer.rs"]
mod plm_lexer;
#[path = "../src/po_lexer.rs"]
mod po_lexer;
#[path = "../src/pov_lexer.rs"]
mod pov_lexer;
#[path = "../src/powershell_lexer.rs"]
mod powershell_lexer;
#[path = "../src/props_lexer.rs"]
mod props_lexer;
#[path = "../src/ps_lexer.rs"]
mod ps_lexer;
#[path = "../src/python_lexer.rs"]
mod python_lexer;
#[path = "../src/r_lexer.rs"]
mod r_lexer;
#[path = "../src/rebol_lexer.rs"]
mod rebol_lexer;
#[path = "../src/registry_lexer.rs"]
mod registry_lexer;
#[path = "../src/rust_lexer.rs"]
mod rust_lexer;
#[path = "../src/sas_lexer.rs"]
mod sas_lexer;
#[path = "../src/scintilla_annotation_runs.rs"]
mod scintilla_annotation_runs;
#[path = "../src/scintilla_annotation_width.rs"]
mod scintilla_annotation_width;
#[path = "../src/scintilla_annotations.rs"]
mod scintilla_annotations;
#[path = "../src/scintilla_autocomplete.rs"]
mod scintilla_autocomplete;
#[path = "../src/scintilla_brace_overlay.rs"]
mod scintilla_brace_overlay;
#[path = "../src/scintilla_byte_classes.rs"]
mod scintilla_byte_classes;
#[path = "../src/scintilla_call_tip.rs"]
mod scintilla_call_tip;
#[path = "../src/scintilla_case.rs"]
mod scintilla_case;
#[path = "../src/scintilla_cell_delete_lines.rs"]
mod scintilla_cell_delete_lines;
#[path = "../src/scintilla_cell_encoding.rs"]
mod scintilla_cell_encoding;
#[path = "../src/scintilla_cell_insert_lines.rs"]
mod scintilla_cell_insert_lines;
#[path = "../src/scintilla_cell_line_end_reset.rs"]
mod scintilla_cell_line_end_reset;
#[path = "../src/scintilla_change_history.rs"]
mod scintilla_change_history;
#[path = "../src/scintilla_character.rs"]
mod scintilla_character;
#[path = "../src/scintilla_contraction.rs"]
mod scintilla_contraction;
#[path = "../src/scintilla_dbcs.rs"]
mod scintilla_dbcs;
#[path = "../src/scintilla_decoration.rs"]
mod scintilla_decoration;
#[path = "../src/scintilla_document_boundary_find.rs"]
mod scintilla_document_boundary_find;
#[path = "../src/scintilla_document_columns.rs"]
mod scintilla_document_columns;
#[path = "../src/scintilla_document_count.rs"]
mod scintilla_document_count;
#[path = "../src/scintilla_document_decode.rs"]
mod scintilla_document_decode;
#[path = "../src/scintilla_document_eol.rs"]
mod scintilla_document_eol;
#[path = "../src/scintilla_document_find.rs"]
mod scintilla_document_find;
#[path = "../src/scintilla_document_fold_highlight.rs"]
mod scintilla_document_fold_highlight;
#[path = "../src/scintilla_document_folded_find.rs"]
mod scintilla_document_folded_find;
#[path = "../src/scintilla_document_indent.rs"]
mod scintilla_document_indent;
#[path = "../src/scintilla_document_last_child.rs"]
mod scintilla_document_last_child;
#[path = "../src/scintilla_document_legacy_find.rs"]
mod scintilla_document_legacy_find;
#[path = "../src/scintilla_document_paragraph.rs"]
mod scintilla_document_paragraph;
#[path = "../src/scintilla_document_position.rs"]
mod scintilla_document_position;
#[path = "../src/scintilla_document_segments.rs"]
mod scintilla_document_segments;
#[path = "../src/scintilla_document_trim.rs"]
mod scintilla_document_trim;
#[path = "../src/scintilla_document_word_move.rs"]
mod scintilla_document_word_move;
#[path = "../src/scintilla_document_word_part.rs"]
mod scintilla_document_word_part;
#[path = "../src/scintilla_edit_caret.rs"]
mod scintilla_edit_caret;
#[path = "../src/scintilla_editor_line_reverse.rs"]
mod scintilla_editor_line_reverse;
#[path = "../src/scintilla_editor_lines_join.rs"]
mod scintilla_editor_lines_join;
#[path = "../src/scintilla_editor_lines_split.rs"]
mod scintilla_editor_lines_split;
#[path = "../src/scintilla_editor_move_lines.rs"]
mod scintilla_editor_move_lines;
#[path = "../src/scintilla_editor_rectangular_paste.rs"]
mod scintilla_editor_rectangular_paste;
#[path = "../src/scintilla_eol_badge.rs"]
mod scintilla_eol_badge;
#[path = "../src/scintilla_fold_marker.rs"]
mod scintilla_fold_marker;
#[path = "../src/scintilla_fold_stroke.rs"]
mod scintilla_fold_stroke;
#[path = "../src/scintilla_geometry.rs"]
mod scintilla_geometry;
#[path = "../src/scintilla_images.rs"]
mod scintilla_images;
#[path = "../src/scintilla_indicator.rs"]
mod scintilla_indicator;
#[path = "../src/scintilla_line_levels.rs"]
mod scintilla_line_levels;
#[path = "../src/scintilla_line_markers.rs"]
mod scintilla_line_markers;
#[path = "../src/scintilla_line_wrap.rs"]
mod scintilla_line_wrap;
#[path = "../src/scintilla_multiline_annotation.rs"]
mod scintilla_multiline_annotation;
#[path = "../src/scintilla_position_cache.rs"]
mod scintilla_position_cache;
#[path = "../src/scintilla_representations.rs"]
mod scintilla_representations;
#[path = "../src/scintilla_run_styles.rs"]
mod scintilla_run_styles;
#[path = "../src/scintilla_scaled_vector.rs"]
mod scintilla_scaled_vector;
#[path = "../src/scintilla_selection.rs"]
mod scintilla_selection;
#[path = "../src/scintilla_style.rs"]
mod scintilla_style;
#[path = "../src/scintilla_subline_lookup.rs"]
mod scintilla_subline_lookup;
#[path = "../src/scintilla_undo_policy.rs"]
mod scintilla_undo_policy;
#[path = "../src/scintilla_unicode.rs"]
mod scintilla_unicode;
#[path = "../src/scintilla_view_caret.rs"]
mod scintilla_view_caret;
#[path = "../src/scintilla_wrap_marker.rs"]
mod scintilla_wrap_marker;
#[path = "../src/scintilla_x_positions.rs"]
mod scintilla_x_positions;
#[path = "../src/scriptol_lexer.rs"]
mod scriptol_lexer;
#[path = "../src/search_result_lexer.rs"]
mod search_result_lexer;
#[path = "../src/sinex_lexer.rs"]
mod sinex_lexer;
#[path = "../src/smalltalk_lexer.rs"]
mod smalltalk_lexer;
#[path = "../src/sml_lexer.rs"]
mod sml_lexer;
#[path = "../src/sorcus_lexer.rs"]
mod sorcus_lexer;
#[path = "../src/specman_lexer.rs"]
mod specman_lexer;
#[path = "../src/spice_lexer.rs"]
mod spice_lexer;
#[path = "../src/stata_lexer.rs"]
mod stata_lexer;
#[path = "../src/sttxt_lexer.rs"]
mod sttxt_lexer;
#[path = "../src/tal_lexer.rs"]
mod tal_lexer;
#[path = "../src/tcl_lexer.rs"]
mod tcl_lexer;
#[path = "../src/toml_lexer.rs"]
mod toml_lexer;
#[path = "../src/vb_lexer.rs"]
mod vb_lexer;
#[path = "../src/x12_lexer.rs"]
mod x12_lexer;
#[path = "../src/yaml_lexer.rs"]
mod yaml_lexer;

use std::{
    ffi::{CStr, c_char},
    sync::Mutex,
};

static CATALOGUE: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy, Debug)]
#[repr(i32)]
enum Lexer {
    Diff,
    Make,
    Props,
    Yaml,
    Json,
    Toml,
    PowerShell,
    Registry,
    Cmake,
    Forth,
    R,
    Batch,
    Smalltalk,
    Inno,
    Kix,
    Null,
    Indent,
    Asn1,
    Sorcus,
    Maxima,
    Conf,
    Rust,
    Po,
    Spice,
    Crontab,
    Lot,
    Mmixal,
    Csound,
    EScript,
    Plm,
    Lout,
    Lisp,
    Eiffel,
    EiffelKeywords,
    BibTex,
    Bullant,
    Stata,
    Ave,
    Gap,
    Asy,
    Apdl,
    Sas,
    Avs,
    Gui4Cli,
    Dmis,
    Specman,
    Dmap,
    Pov,
    Opal,
    Sml,
    Sinex,
    Caml,
    Metapost,
    Rebol,
    Tal,
    Tacl,
    Sttxt,
    Vb,
    VbScript,
    Mssql,
    Cil,
    Ada,
    Scriptol,
    X12,
    Flagship,
    Tcl,
    A68k,
    Ps,
    Cpp,
    CppNoCase,
    Html,
    Xml,
    PhpScript,
    Python,
}

#[derive(Clone, Copy, Debug)]
#[repr(i32)]
enum Mode {
    Whole,
    Lines,
    Partial,
    Edited,
}

unsafe extern "C" {
    fn notex_compare_cell_position_residual_reference() -> bool;
    fn notex_compare_document_last_child_control_reference() -> std::ffi::c_int;
    fn notex_compare_lexer_sparse_control_reference() -> std::ffi::c_int;
    fn notex_compare_lexer_constructor_extras_reference() -> std::ffi::c_int;
    fn notex_compare_lexer_initial_style_reference() -> bool;
    fn notex_compare_document_count_stream_reference() -> std::ffi::c_int;
    fn notex_compare_editor_dispatch_math_reference() -> std::ffi::c_int;
    fn notex_compare_wrap_adapter_reference() -> bool;
    fn notex_compare_lexer_span_reference() -> bool;
    fn notex_compare_lexer_tail_reference() -> bool;
    fn notex_compare_lexer_front_reference() -> bool;
    fn notex_compare_lexer_front_helpers_reference() -> bool;
    fn notex_compare_lexer_derived_properties_reference() -> std::ffi::c_int;
    fn notex_compare_lexer_getter_reference() -> bool;
    fn notex_compare_lexer_metadata_extras_reference() -> std::ffi::c_int;
    fn notex_compare_lexer_support_remaining_reference() -> std::ffi::c_int;
    fn notex_compare_lexer_substyles_control_reference() -> std::ffi::c_int;
    fn notex_compare_lexer_front_defaults_reference() -> bool;
    fn notex_compare_document_boundary_control_reference() -> bool;
    fn notex_compare_run_adapter_control_reference() -> bool;
    fn notex_compare_per_line_markers_reference() -> bool;
    fn notex_compare_per_line_int_control_reference() -> bool;
    fn notex_compare_per_line_annotation_control_reference() -> bool;
    fn notex_compare_windows_d2d_global_reference() -> std::ffi::c_int;
    fn notex_compare_windows_d2d_loader_reference() -> std::ffi::c_int;
    fn notex_compare_undo_remaining_reference() -> std::ffi::c_int;
    fn notex_compare_marker_drawing_reference() -> bool;
    fn notex_compare_engine_defaults_reference() -> bool;
    fn notex_compare_engine_pointer_reference() -> bool;
    fn notex_compare_engine_selectors_reference() -> bool;
    fn notex_compare_lexer_inline_reference() -> bool;
    fn notex_compare_lexer_base_controller_reference() -> bool;
    fn notex_compare_view_constructor_reference() -> bool;
    fn notex_compare_position_residual_reference() -> bool;
    fn notex_compare_document_small_reference() -> bool;
    fn notex_compare_selection_defaults_reference() -> bool;
    fn notex_compare_lexer_keyword_extra_reference() -> bool;
    fn notex_compare_loader_cache_control_reference() -> bool;
    fn notex_compare_change_log_control_reference() -> bool;
    fn notex_compare_change_log_sequence_reference() -> bool;
    fn notex_compare_images_controller_reference() -> bool;
    fn notex_compare_unicode_trim_control_reference() -> bool;
    fn notex_compare_storage_adapter_control_reference() -> bool;
    fn notex_compare_line_storage_control_reference() -> bool;
    fn notex_compare_undo_append_control_reference() -> bool;
    fn notex_compare_windows_d2d_bitmap_reference() -> std::ffi::c_int;
    fn notex_compare_windows_d2d_text_reference() -> std::ffi::c_int;
    fn notex_compare_windows_d2d_clusters_reference() -> std::ffi::c_int;
    fn notex_compare_windows_d2d_font_reference() -> std::ffi::c_int;
    fn notex_compare_windows_d2d_blob_reference() -> std::ffi::c_int;
    fn notex_compare_windows_d2d_layout_reference() -> std::ffi::c_int;
    fn notex_compare_geometry_header_reference() -> bool;
    fn notex_compare_windows_platform_cursor_reference() -> bool;
    fn notex_compare_windows_cursor_policy_reference() -> bool;
    fn notex_compare_editor_ensure_visible_reference() -> bool;
    fn notex_compare_lexer_adapter_policy_reference() -> bool;
    fn notex_compare_cpp_adapter_policy_reference() -> bool;
    fn notex_compare_small_state_headers_reference() -> bool;
    fn notex_compare_call_tip_control_reference() -> bool;
    fn notex_compare_style_font_defaults_reference() -> bool;
    fn notex_compare_scaled_vector_control_reference() -> bool;
    fn notex_compare_adapter_selectors_reference() -> bool;
    fn notex_compare_change_stack_control_reference() -> bool;
    fn notex_compare_annotations_controller_reference() -> bool;
    fn notex_compare_autocomplete_controller_reference() -> bool;
    fn notex_compare_listbox_lifecycle_reference() -> bool;
    fn notex_compare_windows_gdi_draw_reference() -> std::ffi::c_int;
    fn notex_compare_windows_d2d_state_reference() -> std::ffi::c_int;
    fn notex_compare_windows_d2d_draw_reference() -> std::ffi::c_int;
    fn notex_compare_windows_platform_resources_reference() -> bool;
    fn notex_compare_windows_platform_geometry_reference() -> bool;
    fn notex_compare_sparse_vector_reference() -> bool;
    fn notex_compare_elapsed_period_reference() -> bool;
    fn notex_compare_core_character_headers_reference() -> bool;
    fn notex_compare_listbox_items_reference() -> bool;
    fn notex_compare_listbox_geometry_reference() -> bool;
    fn notex_compare_listbox_measure_reference() -> bool;
    fn notex_compare_listbox_draw_reference() -> bool;
    fn notex_compare_listbox_window_reference() -> bool;
    fn notex_compare_windows_gdi_text_reference() -> bool;
    fn notex_compare_windows_platform_dpi_reference() -> bool;
    fn notex_compare_editor_defaults_reference() -> bool;
    fn notex_compare_editor_hover_reference() -> bool;
    fn notex_compare_editor_notifications_reference() -> bool;
    fn notex_compare_editor_modified_reference() -> bool;
    fn notex_compare_selection_header_reference() -> bool;
    fn notex_compare_editor_remaining_state_reference() -> bool;
    fn notex_compare_indicator_header_reference() -> bool;
    fn notex_compare_windows_surface_header_reference() -> bool;
    fn notex_compare_windows_gdi_state_reference() -> bool;
    fn notex_compare_windows_shell_reference() -> bool;
    fn notex_compare_windows_leaf_reference() -> bool;
    fn notex_compare_windows_hanja_reference() -> bool;
    fn notex_compare_windows_render_lifecycle_reference() -> bool;
    fn notex_compare_windows_render_params_reference() -> bool;
    fn notex_compare_editor_text_io_reference() -> bool;
    fn notex_compare_editor_folding_reference() -> bool;
    fn notex_compare_editor_surface_geometry_reference() -> bool;
    fn notex_compare_editor_visibility_reference() -> bool;
    fn notex_compare_editor_caret_view_reference() -> bool;
    fn notex_compare_editor_document_swap_reference() -> bool;
    fn notex_compare_editor_results_reference() -> bool;
    fn notex_compare_windows_message_sci_reference() -> bool;
    fn notex_compare_windows_wnd_proc_reference() -> bool;
    fn notex_compare_windows_thunks_reference() -> bool;
    fn notex_compare_windows_paint_reference() -> bool;
    fn notex_compare_editor_style_messages_reference() -> bool;
    fn notex_compare_editor_styling_reference() -> bool;
    fn notex_compare_editor_replace_reference() -> bool;
    fn notex_compare_editor_history_reference() -> bool;
    fn notex_compare_editor_selection_messages_reference() -> bool;
    fn notex_compare_windows_wheel_reference() -> bool;
    fn notex_compare_windows_message_lifecycle_reference() -> bool;
    fn notex_compare_windows_message_edit_reference() -> bool;
    fn notex_compare_windows_message_key_reference() -> bool;
    fn notex_compare_windows_message_mouse_reference() -> bool;
    fn notex_compare_windows_render_basic_reference() -> bool;
    fn notex_compare_windows_render_creation_reference() -> bool;
    fn notex_compare_editor_clipboard_reference() -> bool;
    fn notex_compare_editor_wrapping_reference() -> bool;
    fn notex_compare_editor_paint_reference() -> bool;
    fn notex_compare_editor_search_reference() -> bool;
    fn notex_compare_run_threads_reference() -> bool;
    fn notex_compare_document_find_policy_reference() -> bool;
    fn notex_compare_windows_caret_reference() -> bool;
    fn notex_compare_windows_cursor_reference() -> bool;
    fn notex_compare_windows_bounds_reference() -> bool;
    fn notex_compare_windows_codec_reference() -> bool;
    fn notex_compare_windows_fold_reference() -> bool;
    fn notex_compare_windows_com_reference() -> bool;
    fn notex_compare_editor_viewport_reference() -> bool;
    fn notex_compare_editor_policy_header_reference() -> bool;
    fn notex_compare_selection_text_reference() -> bool;
    fn notex_compare_editor_transfer_reference() -> bool;
    fn notex_compare_windows_ime_reconvert_reference() -> bool;
    fn notex_compare_windows_im_context_reference() -> bool;
    fn notex_compare_windows_runtime_reference() -> bool;
    fn notex_compare_document_transform_reference() -> bool;
    fn notex_compare_document_helpers_reference() -> bool;
    fn notex_compare_document_eol_controller_reference() -> bool;
    fn notex_compare_document_guards_reference() -> bool;
    fn notex_compare_document_column_controller_reference() -> bool;
    fn notex_compare_editor_mouse_move_reference() -> bool;
    fn notex_compare_editor_legacy_full_reference() -> bool;
    fn notex_compare_editor_helpers_reference() -> bool;
    fn notex_compare_editor_dispatch_reference() -> bool;
    fn notex_compare_edit_view_foreground_reference() -> bool;
    fn notex_compare_view_defaults_reference() -> bool;
    fn notex_compare_break_finder_reference() -> bool;
    fn notex_compare_break_construct_reference() -> bool;
    fn notex_compare_windows_input_tables_reference() -> bool;
    fn notex_compare_windows_ime_basic_reference() -> bool;
    fn notex_compare_windows_ime_inline_reference() -> bool;
    fn notex_compare_editor_pointer_reference() -> bool;
    fn notex_compare_editor_mouse_reference() -> bool;
    fn notex_compare_edit_view_print_reference() -> bool;
    fn notex_compare_edit_view_eol_reference() -> bool;
    fn notex_compare_representation_storage_reference() -> bool;
    fn notex_compare_windows_text_reference() -> bool;
    fn notex_compare_editor_character_reference() -> bool;
    fn notex_compare_edit_view_indicators_reference() -> bool;
    fn notex_compare_edit_view_paint_reference() -> bool;
    fn notex_compare_editor_sort_reference() -> bool;
    fn notex_compare_base_completion_start_reference() -> bool;
    fn notex_compare_base_dispatch_reference() -> bool;
    fn notex_compare_windows_drag_reference() -> bool;
    fn notex_compare_windows_drop_data_reference() -> bool;
    fn notex_compare_windows_clipboard_reference() -> bool;
    fn notex_compare_windows_paste_reference() -> bool;
    fn notex_compare_editor_input_reference() -> bool;
    fn notex_compare_editor_indent_reference() -> bool;
    fn notex_compare_edit_view_carets_reference() -> bool;
    fn notex_compare_edit_view_eol_annotation_reference() -> bool;
    fn notex_compare_edit_view_fold_lines_reference() -> bool;
    fn notex_compare_edit_view_indicator_rect_reference() -> bool;
    fn notex_compare_base_calltip_reference() -> bool;
    fn notex_compare_windows_scroll_reference() -> bool;
    fn notex_compare_windows_formats_reference() -> bool;
    fn notex_compare_editor_rectangular_reference() -> bool;
    fn notex_compare_edit_view_annotation_reference() -> bool;
    fn notex_compare_edit_view_block_caret_reference() -> bool;
    fn notex_compare_document_decode_policy_reference() -> bool;
    fn notex_compare_document_defaults_reference() -> bool;
    fn notex_compare_cell_types_reference() -> bool;
    fn notex_compare_windows_policy_reference() -> bool;
    fn notex_compare_base_shell_reference() -> bool;
    fn notex_compare_lex_state_reference() -> bool;
    fn notex_compare_edit_view_selection_paint_reference() -> bool;
    fn notex_compare_edit_view_line_reference() -> bool;
    fn notex_compare_edit_view_guides_reference() -> bool;
    fn notex_compare_editor_caret_reference() -> bool;
    fn notex_compare_editor_selection_core_reference() -> bool;
    fn notex_compare_editor_positioning_reference() -> bool;
    fn notex_compare_line_layout_reference() -> bool;
    fn notex_compare_document_character_policy_reference() -> bool;
    fn notex_compare_document_indent_control_reference() -> bool;
    fn notex_compare_editor_scroll_reference() -> bool;
    fn notex_compare_editor_navigation_reference() -> bool;
    fn notex_compare_edit_view_decoration_reference() -> bool;
    fn notex_compare_edit_view_background_reference() -> bool;
    fn notex_compare_line_layout_cache_reference() -> bool;
    fn notex_compare_document_ranges_reference() -> bool;
    fn notex_compare_document_sequence_reference() -> bool;
    fn notex_compare_edit_view_fill_reference() -> bool;
    fn notex_compare_editor_commands_reference() -> bool;
    fn notex_compare_regex_controller_reference() -> bool;
    fn notex_compare_edit_view_styled_reference() -> bool;
    fn notex_compare_base_extra_reference() -> bool;
    fn notex_compare_line_tabs_reference() -> bool;
    fn notex_compare_lex_interface_reference() -> bool;
    fn notex_compare_document_styling_reference() -> bool;
    fn notex_compare_document_watchers_reference() -> bool;
    fn notex_compare_document_mutation_reference() -> bool;
    fn notex_compare_document_undo_reference() -> bool;
    fn notex_compare_document_annotations_reference() -> bool;
    fn notex_compare_document_configuration_reference() -> bool;
    fn notex_compare_document_markers_reference() -> bool;
    fn notex_compare_split_vector_reference() -> bool;
    fn notex_compare_partitioning_reference() -> bool;
    fn notex_compare_edit_view_state_reference() -> bool;
    fn notex_compare_edit_view_hit_reference() -> bool;
    fn notex_compare_edit_view_measure_reference() -> bool;
    fn notex_compare_edit_view_layout_reference() -> bool;
    fn notex_compare_container_run_styles_reference() -> bool;
    fn notex_compare_view_style_reference() -> bool;
    fn notex_compare_margin_view_reference() -> bool;
    fn notex_compare_cell_history_reference() -> bool;
    fn notex_compare_cell_measure_reference() -> bool;
    fn notex_compare_cell_basic_reference() -> bool;
    fn notex_compare_cell_control_reference() -> bool;
    fn notex_compare_cell_style_apply_reference() -> bool;
    fn notex_compare_document_brace_reference() -> bool;
    fn notex_compare_document_clock_reference() -> bool;
    fn notex_compare_base_policy_reference() -> bool;
    fn notex_compare_line_index_reference() -> bool;
    fn notex_compare_line_vector_reference() -> bool;
    fn notex_compare_cell_edit_reference() -> bool;
    fn notex_compare_edit_model_reference() -> bool;
    fn notex_compare_unique_string_reference() -> bool;
    fn notex_compare_key_map_reference() -> bool;
    fn notex_compare_regex_format_reference() -> bool;
    fn notex_compare_cell_styles_reference() -> bool;
    fn notex_compare_regex_policy_reference() -> bool;
    fn notex_compare_lexer_shared_reference() -> bool;
    fn notex_compare_character_set_reference() -> bool;
    fn notex_compare_lexer_options_reference() -> bool;
    fn notex_compare_lexer_access_reference() -> bool;
    fn notex_compare_lexer_base_reference() -> bool;
    fn notex_compare_html_lexer_family() -> bool;
    fn notex_compare_python_options_reference() -> bool;
    fn notex_compare_python_reference(text: *const c_char, length: usize) -> bool;
    fn notex_compare_brace_overlay_reference() -> bool;
    fn notex_compare_cell_delete_lines_reference() -> bool;
    fn notex_compare_cell_encoding_reference() -> bool;
    fn notex_compare_cell_line_end_reference() -> bool;
    fn notex_compare_cell_insert_lines_reference() -> bool;
    fn notex_compare_cell_line_end_reset_reference() -> bool;
    fn notex_compare_autocomplete_reference() -> bool;
    fn notex_compare_call_tip_reference() -> bool;
    fn notex_compare_position_cache_reference() -> bool;
    fn notex_compare_edit_caret_reference() -> bool;
    fn notex_compare_editor_case_edit_reference() -> bool;
    fn notex_compare_editor_line_reverse_reference() -> bool;
    fn notex_compare_editor_line_transpose_reference() -> bool;
    fn notex_compare_editor_lines_join_reference() -> bool;
    fn notex_compare_editor_delete_word_line_reference() -> bool;
    fn notex_compare_editor_word_selection_reference() -> bool;
    fn notex_compare_editor_margin_line_selection_reference() -> bool;
    fn notex_compare_editor_line_selection_reference() -> bool;
    fn notex_compare_editor_lines_split_reference() -> bool;
    fn notex_compare_editor_move_lines_reference() -> bool;
    fn notex_compare_editor_rectangular_paste_reference() -> bool;
    fn notex_compare_eol_badge_reference() -> bool;
    fn notex_compare_subline_lookup_reference() -> bool;
    fn notex_compare_view_caret_reference() -> bool;
    fn notex_compare_wrap_marker_reference() -> bool;
    fn notex_compare_line_wrap_reference() -> bool;
    fn notex_compare_x_positions_reference() -> bool;
    fn notex_compare_representations_reference() -> bool;
    fn notex_compare_style_reference() -> bool;
    fn notex_compare_decoration_reference() -> bool;
    fn notex_compare_document_segments_reference() -> bool;
    fn notex_compare_document_decode_reference() -> bool;
    fn notex_compare_document_character_before_reference() -> bool;
    fn notex_compare_document_count_reference() -> bool;
    fn notex_compare_document_columns_reference() -> bool;
    fn notex_compare_document_eol_reference() -> bool;
    fn notex_compare_document_convert_eols_reference() -> bool;
    fn notex_compare_document_find_reference() -> bool;
    fn notex_compare_document_boundary_find_reference() -> bool;
    fn notex_compare_document_folded_find_reference() -> bool;
    fn notex_compare_document_indent_reference() -> bool;
    fn notex_compare_document_backspace_reference() -> bool;
    fn notex_compare_document_legacy_find_reference() -> bool;
    fn notex_compare_document_paragraph_reference() -> bool;
    fn notex_compare_document_position_reference() -> bool;
    fn notex_compare_document_word_part_reference() -> bool;
    fn notex_compare_document_word_move_reference() -> bool;
    fn notex_compare_document_word_class_reference() -> bool;
    fn notex_compare_document_last_child_reference() -> bool;
    fn notex_compare_document_fold_highlight_reference() -> bool;
    fn notex_compare_document_trim_reference() -> bool;
    fn notex_compare_fold_marker_reference() -> bool;
    fn notex_compare_fold_stroke_reference() -> bool;
    fn notex_compare_line_markers_reference() -> bool;
    fn notex_compare_annotations_reference() -> bool;
    fn notex_compare_annotation_runs_reference() -> bool;
    fn notex_compare_annotation_width_reference() -> bool;
    fn notex_compare_multiline_annotation_reference() -> bool;
    fn notex_compare_line_levels_reference() -> bool;
    fn notex_compare_images_reference() -> bool;
    fn notex_compare_indicator_reference() -> bool;
    fn notex_compare_geometry_reference() -> bool;
    fn notex_compare_dbcs_reference() -> bool;
    fn notex_compare_contraction_reference() -> bool;
    fn notex_compare_run_styles_reference() -> bool;
    fn notex_compare_scaled_vector_reference() -> bool;
    fn notex_compare_selection_reference() -> bool;
    fn notex_compare_undo_policy_reference() -> bool;
    fn notex_compare_byte_reference() -> bool;
    fn notex_compare_lexilla_support_reference() -> bool;
    fn notex_compare_lexilla_word_list_reference() -> bool;
    fn notex_compare_character_reference() -> bool;
    fn notex_compare_case_reference() -> bool;
    fn notex_compare_change_history_reference() -> bool;
    fn notex_compare_unicode_reference() -> bool;
    fn notex_compare_search_result_reference(
        text: *const std::ffi::c_char,
        length: usize,
        options: u32,
    ) -> bool;
    fn notex_search_result_malformed_returns() -> bool;
    fn notex_compare_edifact_reference(
        text: *const std::ffi::c_char,
        length: usize,
        options: u32,
    ) -> bool;
    fn notex_edifact_short_ranges_return() -> bool;
    fn notex_metapost_limits_return() -> bool;
    fn notex_x12_partial_ranges_return(text: *const std::ffi::c_char, length: usize) -> bool;
    fn notex_caml_eof_returns() -> bool;
    fn notex_sml_eof_returns() -> bool;
    fn notex_compare_lexer_reference(
        lexer: Lexer,
        text: *const c_char,
        length: usize,
        mode: Mode,
        options: i32,
        error: *mut c_char,
        capacity: usize,
    ) -> bool;
    fn notex_check_lexer_reference_unwind(lexer: Lexer) -> bool;
    fn notex_toml_partial_quote_cut_returns() -> bool;
    fn notex_powershell_partial_comment_cut_returns() -> bool;
    fn notex_plain_initial_empty_indent_is_safe() -> bool;
}

#[test]
fn scintilla_autocomplete_matches_original() {
    assert!(unsafe { notex_compare_autocomplete_reference() });
}

#[test]
fn scintilla_call_tip_matches_original() {
    assert!(unsafe { notex_compare_call_tip_reference() });
}

#[test]
fn scintilla_change_history_matches_original() {
    assert!(unsafe { notex_compare_change_history_reference() });
}

#[test]
fn scintilla_representations_match_original() {
    assert!(unsafe { notex_compare_representations_reference() });
}

#[test]
fn scintilla_x_positions_match_original() {
    assert!(unsafe { notex_compare_x_positions_reference() });
}

#[test]
fn scintilla_line_wrap_matches_original() {
    assert!(unsafe { notex_compare_line_wrap_reference() });
}

#[test]
fn scintilla_position_cache_matches_original() {
    assert!(unsafe { notex_compare_position_cache_reference() });
}

#[test]
fn scintilla_undo_policy_matches_original() {
    assert!(unsafe { notex_compare_undo_policy_reference() });
}

#[test]
fn scintilla_view_caret_matches_original() {
    assert!(unsafe { notex_compare_view_caret_reference() });
}

#[test]
fn scintilla_wrap_marker_matches_original() {
    assert!(unsafe { notex_compare_wrap_marker_reference() });
}

#[test]
fn scintilla_brace_overlay_matches_original() {
    assert!(unsafe { notex_compare_brace_overlay_reference() });
}

#[test]
fn scintilla_fold_stroke_matches_original() {
    assert!(unsafe { notex_compare_fold_stroke_reference() });
}

#[test]
fn scintilla_editor_case_edit_matches_original() {
    assert!(unsafe { notex_compare_editor_case_edit_reference() });
}

#[test]
fn scintilla_editor_rectangular_paste_matches_original() {
    assert!(unsafe { notex_compare_editor_rectangular_paste_reference() });
}

#[test]
fn scintilla_editor_lines_split_matches_original() {
    assert!(unsafe { notex_compare_editor_lines_split_reference() });
}

#[test]
fn scintilla_editor_line_transpose_matches_original() {
    assert!(unsafe { notex_compare_editor_line_transpose_reference() });
}

#[test]
fn scintilla_editor_line_reverse_matches_original() {
    assert!(unsafe { notex_compare_editor_line_reverse_reference() });
}

#[test]
fn scintilla_editor_line_selection_matches_original() {
    assert!(unsafe { notex_compare_editor_line_selection_reference() });
}

#[test]
fn scintilla_editor_margin_line_selection_matches_original() {
    assert!(unsafe { notex_compare_editor_margin_line_selection_reference() });
}

#[test]
fn scintilla_editor_word_selection_matches_original() {
    assert!(unsafe { notex_compare_editor_word_selection_reference() });
}

#[test]
fn scintilla_editor_delete_word_line_matches_original() {
    assert!(unsafe { notex_compare_editor_delete_word_line_reference() });
}

#[test]
fn scintilla_editor_lines_join_matches_original() {
    assert!(unsafe { notex_compare_editor_lines_join_reference() });
}

#[test]
fn scintilla_editor_move_lines_matches_original() {
    assert!(unsafe { notex_compare_editor_move_lines_reference() });
}

#[test]
fn scintilla_edit_caret_matches_original() {
    assert!(unsafe { notex_compare_edit_caret_reference() });
}

#[test]
fn scintilla_eol_badge_matches_original() {
    assert!(unsafe { notex_compare_eol_badge_reference() });
}

#[test]
fn scintilla_multiline_annotation_matches_original() {
    assert!(unsafe { notex_compare_multiline_annotation_reference() });
}

#[test]
fn scintilla_annotation_runs_match_original() {
    assert!(unsafe { notex_compare_annotation_runs_reference() });
}

#[test]
fn scintilla_annotation_width_matches_original() {
    assert!(unsafe { notex_compare_annotation_width_reference() });
}

#[test]
fn scintilla_subline_lookup_matches_original() {
    assert!(unsafe { notex_compare_subline_lookup_reference() });
}

#[test]
fn scintilla_selection_matches_original() {
    assert!(unsafe { notex_compare_selection_reference() });
}

#[test]
fn scintilla_scaled_vector_matches_original() {
    assert!(unsafe { notex_compare_scaled_vector_reference() });
}

#[test]
fn scintilla_style_matches_original() {
    assert!(unsafe { notex_compare_style_reference() });
}

#[test]
fn scintilla_decoration_matches_original() {
    assert!(unsafe { notex_compare_decoration_reference() });
}

#[test]
fn scintilla_document_character_before_matches_original() {
    assert!(unsafe { notex_compare_document_character_before_reference() });
}

#[test]
fn scintilla_document_decode_matches_original() {
    assert!(unsafe { notex_compare_document_decode_reference() });
}

#[test]
fn scintilla_document_count_matches_original() {
    assert!(unsafe { notex_compare_document_count_reference() });
}

#[test]
fn scintilla_document_columns_match_original() {
    assert!(unsafe { notex_compare_document_columns_reference() });
}

#[test]
fn scintilla_document_convert_eols_matches_original() {
    assert!(unsafe { notex_compare_document_convert_eols_reference() });
}

#[test]
fn scintilla_document_eol_matches_original() {
    assert!(unsafe { notex_compare_document_eol_reference() });
}

#[test]
fn scintilla_document_find_matches_original() {
    assert!(unsafe { notex_compare_document_find_reference() });
}

#[test]
fn scintilla_document_folded_find_matches_original() {
    assert!(unsafe { notex_compare_document_folded_find_reference() });
}

#[test]
fn scintilla_document_boundary_find_matches_original() {
    assert!(unsafe { notex_compare_document_boundary_find_reference() });
}

#[test]
fn scintilla_document_fold_highlight_matches_original() {
    assert!(unsafe { notex_compare_document_fold_highlight_reference() });
}

#[test]
fn scintilla_document_last_child_matches_original() {
    assert!(unsafe { notex_compare_document_last_child_reference() });
}

#[test]
fn scintilla_document_word_class_matches_original() {
    assert!(unsafe { notex_compare_document_word_class_reference() });
}

#[test]
fn scintilla_document_word_move_matches_original() {
    assert!(unsafe { notex_compare_document_word_move_reference() });
}

#[test]
fn scintilla_document_word_part_matches_original() {
    assert!(unsafe { notex_compare_document_word_part_reference() });
}

#[test]
fn scintilla_document_position_matches_original() {
    assert!(unsafe { notex_compare_document_position_reference() });
}

#[test]
fn scintilla_document_paragraph_matches_original() {
    assert!(unsafe { notex_compare_document_paragraph_reference() });
}

#[test]
fn scintilla_document_legacy_find_matches_original() {
    assert!(unsafe { notex_compare_document_legacy_find_reference() });
}

#[test]
fn scintilla_document_backspace_matches_original() {
    assert!(unsafe { notex_compare_document_backspace_reference() });
}

#[test]
fn scintilla_document_indent_matches_original() {
    assert!(unsafe { notex_compare_document_indent_reference() });
}

#[test]
fn scintilla_document_trim_matches_original() {
    assert!(unsafe { notex_compare_document_trim_reference() });
}

#[test]
fn scintilla_document_segments_match_original() {
    assert!(unsafe { notex_compare_document_segments_reference() });
}

#[test]
fn scintilla_line_levels_match_original() {
    assert!(unsafe { notex_compare_line_levels_reference() });
}

#[test]
fn scintilla_annotations_match_original() {
    assert!(unsafe { notex_compare_annotations_reference() });
}

#[test]
fn scintilla_line_markers_match_original() {
    assert!(unsafe { notex_compare_line_markers_reference() });
}

#[test]
fn scintilla_fold_marker_matches_original() {
    assert!(unsafe { notex_compare_fold_marker_reference() });
}

#[test]
fn scintilla_indicator_matches_original() {
    assert!(unsafe { notex_compare_indicator_reference() });
}

#[test]
fn scintilla_images_match_original() {
    assert!(unsafe { notex_compare_images_reference() });
}

#[test]
fn scintilla_geometry_matches_original() {
    assert!(unsafe { notex_compare_geometry_reference() });
}

#[test]
fn scintilla_dbcs_matches_original() {
    assert!(unsafe { notex_compare_dbcs_reference() });
}

#[test]
fn scintilla_contraction_matches_original() {
    // Compare sparse edits, fold labels, wrap and display positions against native stores.
    assert!(unsafe { notex_compare_contraction_reference() });
}

#[test]
fn scintilla_run_styles_matches_original() {
    // The fixture compares edits and queries with native stores and a dense model.
    assert!(unsafe { notex_compare_run_styles_reference() });
}

#[test]
fn scintilla_byte_classes_match_original() {
    // The fixture exercises the C++ class layouts, vtables and raw-byte ABI.
    assert!(unsafe { notex_compare_byte_reference() });
}

#[test]
fn scintilla_character_matches_original() {
    // The fixture covers every Unicode value and several dense-cache sizes.
    assert!(unsafe { notex_compare_character_reference() });
    for (ch, expected) in [('é', 2), ('😀', 3), ('\u{2028}', 1), ('\u{a0}', 0)] {
        let category = scintilla_character::categorise(ch as i32);
        assert_eq!(
            scintilla_character::WORD_CLASSES[usize::from(category)],
            expected
        );
    }
}

#[test]
fn scintilla_cell_delete_lines_matches_original() {
    assert!(unsafe { notex_compare_cell_delete_lines_reference() });
}

#[test]
fn scintilla_cell_line_end_matches_original() {
    assert!(unsafe { notex_compare_cell_line_end_reference() });
}

#[test]
fn scintilla_cell_encoding_matches_original() {
    assert!(unsafe { notex_compare_cell_encoding_reference() });
}

#[test]
fn scintilla_cell_insert_lines_matches_original() {
    assert!(unsafe { notex_compare_cell_insert_lines_reference() });
}

#[test]
fn scintilla_cell_line_end_reset_matches_original() {
    assert!(unsafe { notex_compare_cell_line_end_reset_reference() });
}

#[test]
fn scintilla_case_matches_original() {
    // The fixture compares the direct C++ API as well as its virtual converter.
    assert!(unsafe { notex_compare_case_reference() });
}

#[test]
fn scintilla_unicode_matches_original() {
    // The native fixture owns all buffers and tests the Windows C++ ABI.
    assert!(unsafe { notex_compare_unicode_reference() });
}

fn compare(lexer: Lexer, name: &str, text: &[u8], mode: Mode, options: i32) {
    let mut error = [0; 256];
    // The harness reads the given byte slice and writes only into error.
    let matches = unsafe {
        notex_compare_lexer_reference(
            lexer,
            text.as_ptr().cast(),
            text.len(),
            mode,
            options,
            error.as_mut_ptr(),
            error.len(),
        )
    };
    if !matches {
        // Every failure is NUL-terminated by snprintf.
        let error = unsafe { CStr::from_ptr(error.as_ptr()) }.to_string_lossy();
        panic!("{lexer:?} {name}, {mode:?} with options {options}: {error}");
    }
}

fn compare_fixtures(lexer: Lexer, fixtures: &[(&str, &[u8])]) {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    for &(name, fixture) in fixtures {
        // The vendored JSON SciTE.properties disables escapes for *_0.json.
        let options = match lexer {
            Lexer::Json if name.ends_with("_0.json") => 2,
            Lexer::PowerShell => 2,
            Lexer::Batch
            | Lexer::Smalltalk
            | Lexer::Inno
            | Lexer::Kix
            | Lexer::Asn1
            | Lexer::Sorcus
            | Lexer::Maxima
            | Lexer::Conf
            | Lexer::Rust => 0,
            Lexer::R if name == "102Backticks.r" => 2,
            Lexer::Cmake if name == "Bug77_1.cmake" => 16,
            Lexer::Cmake => 0,
            Lexer::Sinex if name.contains("no_comment_fold") => 0,
            _ => 3,
        };
        for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
            compare(lexer, name, fixture, mode, options);
        }
        if matches!(
            lexer,
            Lexer::Cpp
                | Lexer::CppNoCase
                | Lexer::Html
                | Lexer::Xml
                | Lexer::PhpScript
                | Lexer::Python
        ) {
            compare(lexer, name, fixture, Mode::Edited, options);
        }
        let mut crlf = Vec::new();
        for &byte in fixture {
            if byte == b'\n' && crlf.last() != Some(&b'\r') {
                crlf.push(b'\r');
            }
            crlf.push(byte);
        }
        if crlf != fixture {
            for mode in [Mode::Whole, Mode::Lines] {
                compare(lexer, &format!("{name} with CRLF"), &crlf, mode, options);
            }
        }
    }

    let mixed: &[u8] = match lexer {
        Lexer::Ps => b"%%Title: fixture\r\n/Name { (some\n text) 16#FF <~xyz~> }\n",
        Lexer::A68k => b"label: move.l #123,d0 ; TODO \r\n  ext #$AB,%0101 << 3\n",
        Lexer::Tcl => include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/tcl/x.tcl")),
        Lexer::Flagship => b"PROCEDURE main\r\n local x := .t. .and. nil\n x := { ^2020-01-02 }\r\
             /* @param test */\n# include <stdio.h>\n# pragma begindump\n int c = 1;\n# pragma enddump\nreturn\n",
        Lexer::X12 => include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/x12/x.x12")),
        Lexer::Scriptol => b"class Demo\r\n  foo.bar = 1.5\n  x = 'quoted'\r\
            \"\"\"line\r\n  text\"\"\"\n  // comment\n  if x\n    print 12\n",
        Lexer::Ada => b"procedure Demo is\r\nbegin\n <<Again>>\r\
            Value := 16#ff#; bad := 2#2#; y := 1_000.1e-3;\r\n\
            letter := 'a'; z := \x27\x27\x27; a := Vec'Length; p := all'Access;\n\
            text := \"bad\n -- comment\n invalid__name \xff\0\n end Demo;\n",
        Lexer::Cil => b".assembly hello {}\r\n.method public static void main() cil managed {\n\
            IL_0000: ldstr \"quote\\\" value\"\r\n  Foo::member\n /* block\r comment */ ret\n}\n",
        Lexer::Mssql => b"begin\r\n select @@rowcount, @v int, [col] nvarchar, \"id\"\"2\"\n\
            /* outer\n /* inner */ after */\r exec sp_help N'quote''test';\nEND\n",
        Lexer::Vb | Lexer::VbScript => b"#If TEST Then\r\nDim key2$ As String\rPut #1, x\n\
            d = #2020-01-01# : s = \"x\"\"y\"C\n Rem comment\n",
        Lexer::Sttxt => b"FUNCTION_BLOCK sample\r\nVAR_INPUT\nvalue : INT := #16_AF;\rEND_VAR\n\
            IF value >= 1 THEN\n local := SIN(1.2e3); FB1(local);\r\nEND_IF\n\
            (* multi\r\n line *) // comment\n// grouped\n// comment\n{one}\r{two}\n\
            #1d2h3m4s invalid #abcdefgh\n a := 'abc$'end'; b := \"unterminated\r\n \xff\0\n",
        Lexer::Tal | Lexer::Tacl => b"?section one\r\nBEGIN BLOCK\nasm move r0, #1; end;\r\
            !* documentation ! -- comment\n{* block-like }== line\n\
            #builtin |label ^name $function nonreserved field.field @tag\n",
        Lexer::Rebol => b"A preface\r\nReBoL [Title: \"Demo\"]\n print [12x22 1.2.3 12-May-2020 12:22]\r\
            comment {one\r\n {nested} end} print \n {a {braced}\r\n string}\n\
            16#{00AA\r\nFF} \"quote^\" escape\" #\"q\" <xml> %file.r\r\
            f2 f3 f4 f5 f6 f7 f8 http://a a@b.com \xff\0\n",
        Lexer::Sinex => b"%=SNX 2.02\r\n+SOLUTION/ESTIMATE\r * comment\n* continued\r\n\
             12:345:56789 12:345:5678 -1.D+8 .2d-3 2e+ . -0. 0XFF\n\
             -SOLUTION/ESTIMATE\n%=ENDSNX",
        Lexer::Metapost => b"beginfig(1);\ndraw textext(\"example\");\nendfig;\n",
        Lexer::Sml | Lexer::Caml => b"val _ = map (fn x => x + 1) []\r\n\
            (*@rc outer\r (* nested\n *) after *)\r\n #123 #\"a\" #\"ab\"\n\
            datatype t = int\n val n = 0x42 + 1_2 + 1.0e-10\n val q = \"ab\\\"de\"\n",
        Lexer::Opal => b"FUN sample : Bool\r\n DEF sample == IF true THEN 42 ELSE false FI\n\
            /* block\r\n still block ***/\r -- line comment\n--not comment\r\n\
            {\t ( Nat ) [ String ] }\n DEF x = \"escaped \\\" quote\"; \"unterminated\r\n new\" \xff\0",
        Lexer::Pov => b"#declare A = sphere {\r\n texture { pigment { color rgb <1,2,3> } }\n}\n\
            # include \"scene.inc\"\r #wrong\n /* outer\r\n /* nested\n texture */\r still outer */\n\
            //{ start\n //} end\n First Second Third clock sin(.25e-2)\r\n \"unclosed\r\n\xff\0",
        Lexer::Dmap => b"IF a THEN\r\n c = sqrt(.23) + CUSTOM(-2.3e4)\nELSE IF b THEN\r\
            x = 'it''s'\nENDIF\nDO WHILE c > 0\n x = \"a\"\"b\"; y = matrix%value\r\n\
            $ line comment\nENDDO\r\n\xff\0",
        Lexer::Specman => b"header\r\n<'\r\nstruct packet {\n keep value == 0x12;\r\
            sequence body() is {\n Custom @event; //{ begin\r\n //} end\n --! note\r\
            path = 'top.signal'; n = $15;\n #  define FOO\r\n text = \"continued\\\ntext\";\n};\n'>\r\n\xff\0",
        Lexer::Dmis => b"IF(x>2)\r\n  FEAT(label)=POINT,CART,1,-2.3e+4\r  $$ comment\nENDIF\n\
            DO/label\r\n UNSUPPORTED/EXPERIMENTAL\n text='FEAT(abc)'\r\n FEAT(other)\nENDDO\n\xff\0",
        Lexer::Gui4Cli => b"GLOBAL demo\r\nXONLOAD\n TEXT \"some \\\" text\"; SAY 'done'\r\n\
            IF a >= b; SHOW foo\nENDIF\r XBUTTON action\n LABEL foo/*comment\r\n\
            more*/; SAY next\n // note\r\n SAY \xed\x95\x9c\n\xff\0",
        Lexer::Avs => b"function Custom(clip c) {\r\n /* outer\r  /* nested\n crop */\r\n still outer */\n\
            [* alternate\n [* inner *]\r\n *] # inline\n \"\"\"triple\r\n  text\"\"\"\n\
            return Trim(c,2,7).width;\r}\n a = FFVideoSource(\"file.avi\");\r\n\xff\0",
        Lexer::Sas => b"%MACRO m;\r\n  %do i=1 %to 3;\r data sample;\n  set sashelp.class;\r\n\
            x = .5a; y = %substr(s,1,2);\r\n* comment;\r /* block\n end */\r\n\
            // comment;\n  %end; run;\n%mend;\r\nlabel = \"a\nline\";\n\xff\0",
        Lexer::Apdl => b"/PREP7\r\n/TITLE,Sample\n!! comment\r\n*IF,a,eq,1e+3,then\n\
            *DO,i,1,10\nn,1,.5,sqrt(4)\n/Title,'example'\r\n*ENDDO\n*ENDIF\n\
            finish\n  ! last comment\r\n\0",
        Lexer::Asy => b"draw((0,0)--(1,1));\r\n  label(\"a\", (1,1));\r pair p = (0,0);\n\
            if (ok) {\r\n  currentpicture.drawline();\n} else {\n/* comment\r\n  tail */\n}\n\
            # \r\n @macro(2); // comment\n char = 'x';\n broken = \"unterminated\r\n\xff\0",
        Lexer::Gap => b"function(a)\r\n  local x; # comment\n  if true then\r\n\
            Print(\"a\\\"b\", 'c', 0\\\r\n12, 3x, 4\\r, a\\-b, $x, ~y);\r\n\
            fi;\r  return fail;\nend;\n  broken = \"unterminated\r\n\xff\0",
        Lexer::Ave => b"If av.Then\r\n  project = {list, View}\r  enum = #SOME_TYPE\n\
            ' comment\r\n  value = .25f + 0.125\n  text = \"quote\"\r\n\
            elseif x.Then\n  theme = theTheme\nend\n  broken = \"unterminated\r\n\xff\0",
        Lexer::Stata => b"* line note\r\nprogram run\r  double _rate = .25\n\
            display \"escaped \\$ value\"\r\nif x > 1 {\n  y = 3*2 // tail\r\n} else {\n\
            /* block\r\n   note */ byte \xea\xb0\x80\xec\x82\xac\n}\nend\n\xff\0",
        Lexer::Bullant => b"CLASS className\r\n  method run()\r  if x1 >= 10.5 \n\
            # note\r\n  @off multi\r\nline @on\n  text = \"a \\\" quote\"\r\n\
            character = '\\''\n  unclosed = \"oops\n end if end case\nEND;\n\xff\0",
        Lexer::BibTex => b"% lead\r\n@BOOK{key,\n  title = {{nested}\r word},\n  year = 2026,\n\
            note = \"a \\\" quote\",\r\n}\n\\@escaped\n@STRING(journal = \"\")\n\
            @odd{, raw = \xc5\x81 plain}\n\xc5\x80BOOK{test, year=2}\n\xff\0",
        Lexer::Eiffel | Lexer::EiffelKeywords => b"deferred class SAMPLE\r\nfeature\n\
            \t action\r\t do\n\t\t if count >= 2 then\n\t\t\t text := \"quote %\" escaped\"\r\
            \t\t\t char := '%'' -- escaped\n\t\t\t char := 'bad\r\n\t\t end\n\t end\nend\n\xff\0",
        Lexer::Lisp => b"(defun example (name)\r\n  (let ((x #x2A) (y #b101) (z #o17)))\r\
            #| multi\r\ncomment |#\n  (format t \"a\\\" b\" :tag #\\Space #\\() ; end\r\n\
            'symbol #+optional #'function *special* +value+ #16rF)\n\xff\0",
        Lexer::Lout => b"@Doc @Begin\r\n  def @Custom\r  { @Text {a} // b }\n\
            x def .25 a12 @Other \"a \\\"b\" # comment\r\n  \"broken\n@End\r\n\xff\0",
        Lexer::Plm => b"main: PROCEDURE;\r\n  Do while value <= 12A$F;\r  declare x$N byte;\n\
            /* comment on\r\n two lines */\n$control abc\n x := 'don''t';\r\n  end;\nEND;\n\xff\0",
        Lexer::EScript => b"Program main\r\n  var value := .7\rPrint(\"a \\\"b\")\n\
            if value > 0 \\\r\n  /* block\r\ncomment */ else if a.b\n\
            //{\r\n}//\n//# token\r\nendif\nendprogram\n\xff\0",
        Lexer::Csound => b"; setup\r\nsr = 44100\rksmps = 32\ninstr 1\n\
            \t aSignal oscili .25, 440 \\\r\n; continued\r\n\
            \t kGain = p4\nCustom @event $param\r\nendin\r\n\xff\0",
        Lexer::Mmixal => b"@i sample\r\n% comment\rMain ADD $1,$2,3\n\
            \tGET $0,rA\r\n LOC :Data_Segment\n BYTE \"quote\",'a',#FA12\r\n\
            1F 2ADDU (32)-5F\n\xff\0\n",
        Lexer::Lot => b"+ channel\r\n:limit\r\n  01 open\r\n\r\n*short\r\n\
            summary PASSED FAILED\r\nstandalone ABORTED\n\xff\0\r\n",
        Lexer::Crontab => b"#(task\r\nTime: 00 * * * *\nAction:\r\tBEEP\n\\ note\r\n\
            DELAY 150\r\nONCE OnceADay ALL\n\"word %PATH% value\"\r\n\
            <%TASK> <JScript> # tail\n)#\n\xff\0\n",
        Lexer::Spice => b"* startup\r\n.tran 1.2E+6 12e-4\n.param TEMP=23\r\
            Vin a 0 PULSE(0 1 2ns 3ns 4ns)\n\t*~ comment\r\n\
            ALL all sin EXP #20 11..30 2.\n&x |* inside\r\n\xff\0",
        Lexer::Po => b"# translator\r\n#, format, fuzzy\r#. extracted\n#: main.rs:8\n\
            msgctxt \"context\"\r\nmsgid \"original\"\nmsgid_plural \"originals\"\r\
            msgstr[0] \"unicode \xf0\x9f\x8c\xb1\"\n\"continue\"\r\nmsgstr[1] \"unterminated\r\n\
            \t  \r\n\x0bmsgid_extra \"escaped \\\"quoted\\\" text\"\n\xff\0",
        Lexer::Rust => b"#!/bin/rust\r\nfn main() {\n    let raw = r###\"hi\r\nworld\"###;\n}\n\
            r#type r#self r#crate r#Self 0x12u128 0b__2 1e-2f64 2..3 1.method()\r\n\
            /// documentation\n/* outer\n/*! nested */ end */\r//{\n} else {\n//}\n\
            b\"latin\\xff\" cr##\"c\"\n\"## c\"\\u{1F980}\" b'\xff' '\\x07' '\\u{1234567}' 'a '\xc3\xa9' \"\\q\"\xff\0",
        Lexer::Conf => b"# comment\r\nListen 127.0.0.1:9001\rDocumentRoot /www\n\
            Options On followSymlinks\r\nServerName example.com.\n\
            dir \"c:\\files\\\"x\"\r\nnext=.ext_$*/foo\nunclosed \"text\r\ncontinued \xff\0",
        Lexer::Maxima => b"/* comment\r\nplus */ if q then foo(x)$\n\
            1e-6 2f+7 3g-1 4b+9 25. alpha\n\"x\\\"y\\\\z\" 'f(x)\r\n\
            \xce\xb2(\xce\xb8) alpha\t\x0b(x) 39\x0c99\xff\0",
        Lexer::Sorcus => b"MODE=10\r\nCHANNEL M7 17\rON; ignored\n\
            on OFF READ SAME\r\nMODE=\"closed\"PARAMETER\n\
            \"unclosed\r\nnext = 23\n\"x\"'comment\nM17 34 m7 M_7 \xff\0",
        Lexer::Asn1 => b"Example DEFINITIONS ::= BEGIN\r\n-- comment\rDESCRIPTION \"multi\nline\"\
            \x20 identifier\nsample OBJECT IDENTIFIER ::= { parent 6 01 leaf(2) }\n\
            trap ::= 12\r\nSYNTAX INTEGER { current(1), obsolete(2) }\n\
            digits -12 +3 word2 hyphen-name \xff\0\r\nEND",
        Lexer::Kix => b"; line comment\r\nIF Exist($name)\r/* block\ncomment */\n\
            $r\xffaw = &12 + .45 - 69\r\n@USERID @unknown @DATE\n\
            $name = 'single' + \"double\"\r\nSELECT @ERROR\nCASE Len($abc)\0\nENDSELECT",
        Lexer::Inno => b"  ; comment\r\n #DeFiNe test\r\n[Setup]\nAppName    = abc{app}\n\
            [Files]\rSource: a; DestDir : b\n[Messages]\r\nMyMsg=\"none\" {cm:a}\n\
            [CustomMessages]\n[Code]\r\nfunction Run(): Boolean;\n{ multiline\r\n comment }\rbegin\n\
            (* round\r\ncomment *)\n// slash\r\nend;\n[Registry]\n[Setup]\ncustomword: MyValue \xff\0",
        Lexer::Smalltalk => b"\"comment\r\nbody\"\n'quoted ''string\rand newline'\r\n\
            self super nil true false OtherName do: isNil ifTrue: SomeGlobal:\r\n\
            #() #<+> #foo:bar: #'quoted ''symbol' ^16r-AB.5 36rZ.d2 1.23s4 -1.2d-3 2q+8\n\
            2147483648rXYZ 9223372036854775808rABC 18446744073709551616rXYZ\r\n\
            $a $\xf0\x9f\x8c\xb1 $ \xff\0",
        Lexer::Batch => b":: heading\r\n :label \tcomment\rE:\\\r\n@echo:here|more\n\
            set x=1 ^\r\n goto example\ncall :target\rif exist Path\\file.exe sample.cmd\n\
            echo ^| !path! %1x %* %%a %~dp0 %~notvalid %%~fx %%~ %% %%/ %PATH%and %!% !bang!x\r\n\
            start /min sample.cmd\n.\\sample.exe\r\n  \xff\0",
        Lexer::Json => b"{\r\n  \"@context\": \"https://example.test\",\r  \"escape\": \"\\u00DF\\q\",\n\
            \x20 \"text\": \"\xf0\x9f\x98\x80\0\xff\xe2\x82\", // comment\r\n\r  \"array\": [true, null, 3.14],\n\
            \x20 \"long\": \"",
        Lexer::Toml => b"# comment\r[table]\n[[items]]\r\nk = \"\"\"a\"\"\"\"\"\n\
            quoted = '''example'''''\nnumber = 1987-07-05T17:45:00.123-07:00\n\
            values = [true, nan, 0o755, { inline = \"\xff\xe2\x82\" }]\r\nlong = \"",
        Lexer::PowerShell => b"#region heading\r\nif ($x -eq 1E-2) { Write-Host \"text\" }\n\
            else { cat 7z }\r#endregion\n<#\r\n .Synopsis doc\n .Unknown not-doc\n#>\r\n\
            @\"\n here literal\r\n\"@\n Write-Host \"\xff\xe2\x82\"\r\n<#\n  ",
        Lexer::Registry => b"Windows Registry Editor Version 5.00\r\n\r\n[HKEY_CURRENT_USER\\Software\\notex]\r\n\
            \"Name\"=\"test \\\"quoted\\\"\"\n\"Hex\"=hex(2):01,02,\\\r\n  03,04\n\
            @=dword:00000001\r\n; note\r[HKEY_CLASSES_ROOT\\CLSID\\{12345678-1234-1234-1234-123456789abc}]\n",
        Lexer::Cmake => b"cmake_minimum_required(VERSION 3.22)\r\nproject(Example)\rset(PATH \x24{ONE_TWO})\n\
            IF(APPLE)\n  set(X 1)\nELSEIF(MSVC90)\r\n  message(\"b\")\nELSE()\n  set(X 2)\nENDIF()\n\
            if(C)\nelse()\nendif()\nmessage(\"\xff\xe2\x82",
        Lexer::R => b"if (x) {\r\n  abbreviate(\"\\u{1234}\\377\")\n} else {\r  acme(0xFFp-2i)\n}\n\
            y <- r\"---(raw\r\nbody)---\"\nR'--[literal\rbody]--'\n\x60backtick\x60 %in% 2\n\
            broken %infix\nraw <- r\"---(\xff\xe2\x82",
        Lexer::Yaml => {
            b"---\r\n# title\r# next\nroot:\n  enabled: true # note\n\
            \x20 quoted: \"a: # b\"\n  alias: *link\n  count: -1.2, 3\n  block: >+ # comment\n\
            \x20   body\r\n\n    continued\n  bad: |2\n\tbad indent\n...\nraw: v\0new\nlong: "
        }
        _ => {
            b"  ; comment\r\n[a]\r[b]\nifdef X\r\ninclude x\nx := $(v)\n\
            \t@echo $(x) # shell\r\n@@ hunk\n--- 12\0/path\r\n+++ new\n+- patched\n\xff\xfe:value"
        }
    };
    let mut long = vec![b' '; 4095];
    long.extend_from_slice(b"\r\n");
    long.extend_from_slice(mixed);
    long.extend(std::iter::repeat_n(b'k', 12_311));
    long.extend_from_slice(match lexer {
        Lexer::Json => b"\",\r\n  \"end\": false\r\n}\n",
        Lexer::Toml => b"\"\r\n",
        Lexer::PowerShell => b"\r\n#>\r\n",
        Lexer::Cmake => b"\")\r\n",
        Lexer::Registry => b"\n",
        Lexer::R => b"\n)---\"\r\n",
        _ => b"=$(a$(b))\r\n",
    });
    let options: &[i32] = match lexer {
        Lexer::Json => &[0, 1, 2, 3, 4, 8, 11],
        Lexer::PowerShell => &[0, 1, 2, 3, 4, 8, 16, 17, 18, 19],
        Lexer::Cmake => &[0, 4, 8, 16, 24],
        Lexer::Forth => &[0, 4, 8],
        Lexer::R => &[0, 1, 2, 3, 4, 8, 16, 17, 18, 19],
        _ => &[0, 1, 2, 3, 4],
    };
    for &options in options {
        compare(lexer, "empty", b"", Mode::Whole, options);
        compare(
            lexer,
            "mixed EOL and raw bytes",
            mixed,
            Mode::Lines,
            options,
        );
        compare(
            lexer,
            "long line and split CRLF",
            &long,
            Mode::Partial,
            options,
        );
    }

    // Repeatable coverage of partial styling and odd input bytes.
    let mut random = 0x22_ad99_u32;
    let mut next = || {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 16) as usize
    };
    let alphabet: &[u8] = if matches!(lexer, Lexer::Apdl) {
        b"\n\r \t\x0b#;![]@:=+-()$xY0"
    } else {
        b"\n\r \t\x0b#;![]@:=+-()$xY0\xff"
    };
    for case in 0..128 {
        let input: Vec<u8> = (0..next() % 600)
            .map(|_| {
                if next() % 4 == 0 {
                    let byte = next() as u8;
                    // The original APDL fold table is indexed by a signed
                    // char. Keep its reference comparison in the ASCII range.
                    if matches!(lexer, Lexer::Apdl) {
                        byte & 0x7f
                    } else {
                        byte
                    }
                } else {
                    alphabet[next() % alphabet.len()]
                }
            })
            .collect();
        compare(
            lexer,
            &format!("random case {case}"),
            &input,
            Mode::Partial,
            case % 5,
        );
    }
    assert!(
        unsafe { notex_check_lexer_reference_unwind(lexer) },
        "{lexer:?} lost native exception propagation"
    );
}

#[test]
fn diff_matches_original() {
    compare_fixtures(
        Lexer::Diff,
        &[
            (
                "AllStyles.diff",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/diff/AllStyles.diff")),
            ),
            (
                "LongLine.diff",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/diff/LongLine.diff")),
            ),
        ],
    );
}

#[test]
fn make_matches_original() {
    compare_fixtures(
        Lexer::Make,
        &[
            (
                "x.mak",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/makefile/x.mak")),
            ),
            (
                "40Comment.mak",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/makefile/40Comment.mak")),
            ),
            (
                "longline.mak",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/makefile/longline.mak")),
            ),
        ],
    );
}

#[test]
fn json_matches_original() {
    compare_fixtures(
        Lexer::Json,
        &[
            (
                "AllStyles.json",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/json/AllStyles.json")),
            ),
            (
                "embedded_0.json",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/json/embedded_0.json")),
            ),
            (
                "embedded_1.json",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/json/embedded_1.json")),
            ),
            (
                "processed_0.json",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/json/processed_0.json")),
            ),
            (
                "processed_esc_0.json",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/json/processed_esc_0.json")),
            ),
            (
                "processed_esc_1.json",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/json/processed_esc_1.json")),
            ),
        ],
    );
}

#[test]
fn properties_matches_original() {
    compare_fixtures(
        Lexer::Props,
        &[
            (
                "Issue96Folding.props",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/props/Issue96Folding.props")),
            ),
            (
                "example.session",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/props/example.session")),
            ),
        ],
    );
}

#[test]
fn yaml_matches_original() {
    compare_fixtures(
        Lexer::Yaml,
        &[
            (
                "x.yaml",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/yaml/x.yaml")),
            ),
            (
                "longline.yaml",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/yaml/longline.yaml")),
            ),
            (
                "326-textOverEmpty.yaml",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/yaml/326-textOverEmpty.yaml")),
            ),
        ],
    );
}

#[test]
fn toml_matches_original() {
    compare_fixtures(
        Lexer::Toml,
        &[(
            "AllStyles.toml",
            include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/toml/AllStyles.toml")),
        )],
    );
}

#[test]
fn toml_partial_quote_cut_terminates() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    assert!(unsafe { notex_toml_partial_quote_cut_returns() });
}

#[test]
fn powershell_matches_original() {
    compare_fixtures(
        Lexer::PowerShell,
        &[
            (
                "AllStyles.ps1",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/powershell/AllStyles.ps1")),
            ),
            (
                "CharacterTruncation.ps1",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/powershell/CharacterTruncation.ps1")),
            ),
            (
                "NumericLiterals.ps1",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/powershell/NumericLiterals.ps1")),
            ),
            (
                "Pull92.ps1",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/powershell/Pull92.ps1")),
            ),
            (
                "Pull99Comment.ps1",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/powershell/Pull99Comment.ps1")),
            ),
        ],
    );
}

#[test]
fn powershell_partial_comment_cut_terminates() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    assert!(unsafe { notex_powershell_partial_comment_cut_returns() });
}

#[test]
fn registry_matches_original() {
    compare_fixtures(
        Lexer::Registry,
        &[
            (
                "registry sections and continued values",
                b"Windows Registry Editor Version 5.00\r\n\r\n[HKEY_CURRENT_USER\\Software\\notex]\n\
                  \"Name\"=\"test %1 %*\"\r\n\"Hex\"=hex(2):01,02,\\\r\n  03,04\n@=dword:00000001\r\n",
            ),
            (
                "removed and malformed registry entries",
                b"[-HKEY_CURRENT_USER\\Software\\notex]\n\"Removed\"=-\r\"bad\"=\"\xe2\x82\xff\"",
            ),
        ],
    );
}

#[test]
fn cmake_matches_original() {
    compare_fixtures(
        Lexer::Cmake,
        &[
            (
                "Bug77_0.cmake",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/cmake/Bug77_0.cmake")),
            ),
            (
                "Bug77_1.cmake",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/cmake/Bug77_1.cmake")),
            ),
            (
                "388_overread.cmake",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/cmake/388_overread.cmake")),
            ),
        ],
    );
}

#[test]
fn forth_matches_original() {
    compare_fixtures(
        Lexer::Forth,
        &[
            (
                "AllStyles.forth",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/forth/AllStyles.forth")),
            ),
            (
                "Issue351.forth",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/forth/Issue351.forth")),
            ),
        ],
    );
}

#[test]
fn r_matches_original() {
    compare_fixtures(
        Lexer::R,
        &[
            (
                "AllStyles.r",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/r/AllStyles.r")),
            ),
            (
                "102Backticks.r",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/r/102Backticks.r")),
            ),
        ],
    );
}

#[test]
fn batch_matches_original() {
    compare_fixtures(
        Lexer::Batch,
        &[
            (
                "x.bat",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/batch/x.bat")),
            ),
            (
                "Issue115.bat",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/batch/Issue115.bat")),
            ),
            (
                "Issue222.bat",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/batch/Issue222.bat")),
            ),
        ],
    );
}

#[test]
fn smalltalk_matches_original() {
    compare_fixtures(
        Lexer::Smalltalk,
        &[(
            "ClassificationTable.st",
            include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/smalltalk/ClassificationTable.st")),
        )],
    );
}

#[test]
fn inno_matches_original() {
    compare_fixtures(
        Lexer::Inno,
        &[(
            "x.iss",
            include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/inno/x.iss")),
        )],
    );
}

#[test]
fn kix_matches_original() {
    compare_fixtures(
        Lexer::Kix,
        &[(
            "login.kix",
            b"; login script\nIF Len(@USERID) > 0\n\
                \x20 $path = 'home' + @USERID\n\
                \x20 /* comment over\n\
                \x20 multiple lines */\n\
                \x20 IF Exist($path)\n\
                \x20   $stamp = @DATE\n\
                \x20 ENDIF\nENDIF\n",
        )],
    );
}

#[test]
fn plain_lexers_match_original() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    let fixture = b"root\r\n\tchild\r\n\t  nested\n \t\nline\rfollowing\xff\0\r  end";
    for lexer in [Lexer::Null, Lexer::Indent] {
        for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
            for options in [0, 4] {
                compare(lexer, "plain document", fixture, mode, options);
            }
        }
    }
    compare(Lexer::Null, "empty document", b"", Mode::Whole, 0);
    // The vendor indentation fold reads before the document on this input.
    assert!(unsafe { notex_plain_initial_empty_indent_is_safe() });
}

#[test]
fn asn1_matches_original() {
    compare_fixtures(
        Lexer::Asn1,
        &[(
            "sample.mib",
            b"SAMPLE-MIB DEFINITIONS ::= BEGIN\n\
                IMPORTS OBJECT IDENTIFIER FROM SNMPv2-SMI;\n\
                sample OBJECT IDENTIFIER ::= { enterprises 9000 }\n\
                child OBJECT-TYPE\n\
                \x20 SYNTAX INTEGER\n\
                \x20 STATUS current\n\
                \x20 DESCRIPTION \"An example\"\n\
                \x20 ::= { sample 1 }\nEND\n",
        )],
    );
}

#[test]
fn sorcus_matches_original() {
    compare_fixtures(
        Lexer::Sorcus,
        &[(
            "installation",
            b"; hardware setup\nMODE=ON\nCHANNEL=M7\nREAD=32\n",
        )],
    );
    assert!(unsafe { notex_check_lexer_reference_unwind(Lexer::Sorcus) });
}

#[test]
fn maxima_matches_original() {
    compare_fixtures(
        Lexer::Maxima,
        &[(
            "example.mac",
            b"/* setup */\nfor i thru 4 do print(i)$\nplot2d(sin(x), [x,0,2*%pi]);\n",
        )],
    );
    assert!(unsafe { notex_check_lexer_reference_unwind(Lexer::Maxima) });
}

#[test]
fn conf_matches_original() {
    compare_fixtures(Lexer::Conf, &[("httpd.conf", b"ServerName example.local\nListen 127.0.0.1:8080\nDocumentRoot \"C:/serve\"\nOptions FollowSymlinks\n")]);
    assert!(unsafe { notex_check_lexer_reference_unwind(Lexer::Conf) });
}

#[test]
fn rust_source_lexer_matches_original() {
    compare_fixtures(Lexer::Rust, &[("example.rs", b"#![allow(dead_code)]\nfn main() {\n    let value = 0xffusize;\n    let text = r##\"embedded #\"##;\n    println!(\"{text} {value}\");\n}\n")]);
    assert!(unsafe { notex_check_lexer_reference_unwind(Lexer::Rust) });
}

#[test]
fn gettext_po_matches_original() {
    compare_fixtures(
        Lexer::Po,
        &[(
            "messages.po",
            b"# translator comment\n# a second comment\n#, fuzzy, c-format\n\
                msgctxt \"message\"\nmsgid \"one result\"\nmsgid_plural \"many results\"\n\
                msgstr[0] \"one translation\"\nmsgstr[1] \"many translations\"\n\n\
                \x20\x20msgid \"\"\n\"wrapped \"\n\"original text\"\nmsgstr \"\"\n\
                \"wrapped translation\"\n",
        )],
    );
}

#[test]
fn spice_matches_original() {
    compare_fixtures(
        Lexer::Spice,
        &[
            (
                "netlist.cir",
                b"* RC filter\nVin in 0 SIN(0 1 2k)\nR1 in out 4.7k\n\
                    C1 out 0 50n\n.tran 10u 5m\n.param temp=20\n.end\n",
            ),
            (
                "mixed line endings and punctuation",
                b".AC DEC 1e-3 2E+6 1..2\r\n  * inline *~ ignore\rALL + COS(x)\n\
                    .PARAM \xc3\xa9=1\x0b#abc/2\n.end",
            ),
        ],
    );
}

#[test]
fn crontab_matches_original() {
    compare_fixtures(
        Lexer::Crontab,
        &[(
            "schedule.tab",
            b"#(morning\nTime: 0 6 * * *\nAction:\n\tBEEP\n\
                \tDELAY 12\n\t\"home is %USERPROFILE%\"\nOnceADay\n)#\n",
        )],
    );
}

#[test]
fn mpt_lot_matches_original() {
    compare_fixtures(
        Lexer::Lot,
        &[(
            "results.lot",
            b"+ pins\r\n: test range\r\n  pin1 result\r\n* fail pin2\r\n\
                | group\r\n---\r\nABORTED\r\n  \r\nFAILED",
        )],
    );
}

#[test]
fn mmixal_matches_original() {
    compare_fixtures(
        Lexer::Mmixal,
        &[(
            "sample.mms",
            b"@i sample\n% comment\nMain ADD $1,$2,3\n GET $0,rA\n LOC Data_Segment\n\
                Test TRAP 0,Fputs,0\n BYTE \"unfinished\n BYTE 'unterminated",
        )],
    );
}

#[test]
fn csound_matches_original() {
    compare_fixtures(
        Lexer::Csound,
        &[(
            "instrument.orc",
            b"; orchestra\nsr = 44100\ninstr 1\n aSignal oscili 0.2, 440\n\
                kGain = p4\n out aSignal\nendin\n",
        )],
    );
}

#[test]
fn escript_matches_original() {
    compare_fixtures(
        Lexer::EScript,
        &[(
            "example.src",
            b"Program Example()\n  var myValue := 1.5;\n  print(\"text\"); // comment\n\
                endprogram\n",
        )],
    );
}

#[test]
fn plm_matches_original() {
    compare_fixtures(
        Lexer::Plm,
        &[
            (
                "example.plm",
                b"INIT: PROCEDURE;\n DECLARE X BYTE;\n DO;\n X = 'A''B';\n END;\n END;\n",
            ),
            (
                "directives.plm",
                b"$TITLE('Fixture')\r\n/* note */\r\nvalue := 2$3AF;\n",
            ),
        ],
    );
}

#[test]
fn lout_matches_original() {
    compare_fixtures(
        Lexer::Lout,
        &[(
            "document.lt",
            b"@Include {doc}\n@Doc @Begin\n  def @Custom\n  @Text { value | 1.4 }\n@End\n",
        )],
    );
}

#[test]
fn lisp_matches_original() {
    compare_fixtures(
        Lexer::Lisp,
        &[(
            "document.lsp",
            b"(defun hello (name)\n  (format t \"hi ~A\" name)\n  (loop for n collect n))\n",
        )],
    );
}

#[test]
fn eiffel_variants_match_original() {
    let input = b"class SAMPLE\nfeature\n    run\n    do\n        -- note\n        if True then\n            x := .25\n        end\n    end\nend\n";
    compare_fixtures(Lexer::Eiffel, &[("sample.e", input)]);
    compare_fixtures(Lexer::EiffelKeywords, &[("sample.e", input)]);
}

#[test]
fn bibtex_matches_original() {
    compare_fixtures(
        Lexer::BibTex,
        &[("refs.bib", b"@article{label,\n  title = {A {Title}},\n  year = 2025\n}\n\n@string{journal = \"Example\"}\n")],
    );
}

#[test]
fn bullant_matches_original() {
    compare_fixtures(
        Lexer::Bullant,
        &[(
            "sample.ant",
            b"class Item;\n  method run;\n  # note\n  value = 1.2\n  end method;\nend class;\n",
        )],
    );
}

#[test]
fn stata_matches_original() {
    compare_fixtures(
        Lexer::Stata,
        &[(
            "sample.do",
            b"* note\nprogram sample\n  double value = .25\n  display \"test\"\nend\n",
        )],
    );
}

#[test]
fn avenue_matches_original() {
    compare_fixtures(
        Lexer::Ave,
        &[(
            "sample.ave",
            b"if test then\n  av = Project.FindDoc(\"Main\")\n  types = #ACTIVE_VIEW\nend\n",
        )],
    );
}

#[test]
fn gap_matches_original() {
    compare_fixtures(
        Lexer::Gap,
        &[(
            "sample.g",
            b"x := function(a)\n  if a then\n    return Print(a);\n  fi;\nend;\n",
        )],
    );
}

#[test]
fn asymptote_matches_original() {
    compare_fixtures(
        Lexer::Asy,
        &[(
            "sample.asy",
            b"import graph;\ndraw((0,0)--(2,3));\n  label(\"p\", (1,2));\npair q;\n",
        )],
    );
}

#[test]
fn apdl_matches_original() {
    compare_fixtures(
        Lexer::Apdl,
        &[(
            "sample.mac",
            b"/prep7\n*do,i,1,9\n  n,i,sqrt(9),all\n*enddo\nfinish\n",
        )],
    );
}

#[test]
fn sas_matches_original() {
    compare_fixtures(
        Lexer::Sas,
        &[(
            "sample.sas",
            b"data sample;\n  set sashelp.class;\n  value = %eval(3 + 4);\nrun;\n",
        )],
    );
}

#[test]
fn avisynth_matches_original() {
    compare_fixtures(
        Lexer::Avs,
        &[(
            "sample.avs",
            b"function Custom(clip c) {\n  return Trim(c,2,7).width;\n}\n",
        )],
    );
}

#[test]
fn gui4cli_matches_original() {
    compare_fixtures(
        Lexer::Gui4Cli,
        &[(
            "sample.gui",
            b"GLOBAL demo\nXONLOAD\n  TEXT 'hello'; SAY 'ok'\n  IF x >= y\n  ENDIF\n",
        )],
    );
}

#[test]
fn dmis_matches_original() {
    compare_fixtures(
        Lexer::Dmis,
        &[(
            "sample.dmi",
            b"IF(x>2)\n  FEAT(label)=POINT,CART,1,-2.3e+4\nENDIF\n",
        )],
    );
}

#[test]
fn specman_matches_original() {
    compare_fixtures(
        Lexer::Specman,
        &[(
            "sample.e",
            b"<'\nstruct packet {\n  keep value == 0x12;\n};\n'>\n",
        )],
    );
}

#[test]
fn dmap_matches_original() {
    compare_fixtures(
        Lexer::Dmap,
        &[(
            "sample.dmap",
            b"IF a THEN\n  c = sqrt(.23)\nELSE IF b THEN\n  c = 2\nENDIF\n",
        )],
    );
}

#[test]
fn pov_ray_matches_original() {
    let mut long_string = vec![b'"'];
    long_string.extend([b'a'; 257]);
    long_string.extend_from_slice(b"overflow\"\r\n");
    compare_fixtures(
        Lexer::Pov,
        &[
            (
                "scene.pov",
                b"#declare A = sphere {\n  pigment { color rgb <1,0,0> }\n}\n",
            ),
            ("long.pov", &long_string),
        ],
    );
}

#[test]
fn opal_matches_original() {
    compare_fixtures(
        Lexer::Opal,
        &[(
            "sample.opal",
            b"FUN sample : Bool\nDEF sample == IF true THEN 42 ELSE false FI\n",
        )],
    );
}

#[test]
fn search_result_matches_original() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    for sample in 0..24 {
        let ending = ["\r\n", "\n", "\r"][sample % 3];
        let mut text = format!(
            "Search \"x\" (3 hits){ending}  E:\\sample.txt (3 hits){ending}\tLine 1: x x{ending}\tLine {}: 가나다abcd{ending}",
            100 + sample
        );
        if sample & 4 != 0 {
            text.push_str(&format!(
                "{ending}Search \"abc\" (1 hit){ending}  E:\\second.txt{ending}"
            ));
        }
        text.push_str("\tLine 211: xxxxx");
        if sample & 8 != 0 {
            text.push_str(ending);
        }
        for options in 0..128 {
            assert!(
                unsafe {
                    notex_compare_search_result_reference(text.as_ptr().cast(), text.len(), options)
                },
                "searchResult sample {sample}, options {options}"
            );
        }
    }
}

#[test]
fn search_result_malformed_and_long_lines_return() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    assert!(unsafe { notex_search_result_malformed_returns() });
}

#[test]
fn sml_matches_original() {
    compare_fixtures(
        Lexer::Sml,
        &[(
            "example.sml",
            b"val _ = map (fn x => x + 1) []\n(*@rc outer (* nested *) after *)\n",
        )],
    );
}

#[test]
fn sml_eof_terminates() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    assert!(unsafe { notex_sml_eof_returns() });
}

#[test]
fn sinex_matches_original() {
    compare_fixtures(
        Lexer::Sinex,
        &[
            (
                "AllStyles_no_comment_fold.snx",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/sinex/AllStyles_no_comment_fold.snx")),
            ),
            (
                "AllStyles_comment_fold.snx",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/sinex/AllStyles_comment_fold.snx")),
            ),
        ],
    );
}

#[test]
fn edifact_matches_original() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    let snippets = [
        "UNB+HEAD:0'",
        "UNG+GRP'",
        "UNH+100+DOC:2'",
        "FTX+100?:escaped?'quote?+data'",
        "BGM+中文:xx'",
        "UNT+12+100'",
        "UNE+1'",
        "UNZ+1'",
        "ZZZ+no terminator",
        "junk data with enough padding",
        "CCC+line\nbroken'",
        "  \t",
    ];
    let compare = |text: &str, sample: usize| {
        for options in 0..16 {
            assert!(
                unsafe {
                    notex_compare_edifact_reference(text.as_ptr().cast(), text.len(), options)
                },
                "EDIFACT sample {sample}, options {options}"
            );
        }
    };
    for sample in 0..64 {
        let ending = ["\r\n", "\n", "\r"][sample % 3];
        let mut text = String::new();
        if sample & 1 != 0 {
            text.push_str("UNA:+.? '");
            text.push_str(ending);
        }
        for part in 0..6 {
            text.push_str(snippets[(sample + part * 7) % snippets.len()]);
            text.push_str(ending);
        }
        compare(&text, sample);
    }
    compare(
        " \r\nUNA;,!^ ~\r\nUNG;group~\r\nUNH;1~\nFTX;C^~D;,E^,F~\nUNT;4~\r\nUNE;1~\r\n",
        64,
    );
}

#[test]
fn edifact_short_ranges_return() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    assert!(unsafe { notex_edifact_short_ranges_return() });
}

#[test]
fn caml_matches_original() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    let vendor = include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/caml/AllStyles.ml"));
    let dialects = b"let number = 0b101 + 0o77 + 0xFF\nlet c = 'q'\n\
        val word = 0wxAB + 1.2e~5\nval c = #\"a\\ \r\n \\b\"\n\
        (*@rc outer (* nested *) after *)\n";
    for options in 0..8 {
        for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
            compare(Lexer::Caml, "AllStyles.ml", vendor, mode, options);
            compare(Lexer::Caml, "OCaml and SML", dialects, mode, options);
        }
    }
}

#[test]
fn caml_eof_terminates() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    assert!(unsafe { notex_caml_eof_returns() });
}

#[test]
fn metapost_matches_original() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    let headers = [
        "",
        "% interface=none",
        "% interface=mp",
        "% interface=metafun",
        "%D \\module",
    ];
    for header in headers {
        for ending in ["\r\n", "\n", "\r"] {
            let mut text = [
                header,
                "beginfig(1); draw textext(\"sample\");",
                "if known x: draw btex $xyz$ etex else: x := 1 fi;",
                "% draw known x: meta % textext",
                "def starts_underscore(expr t) = enddef;",
                "endfig;",
            ]
            .join(ending);
            text.push_str(ending);
            for options in 0..16 {
                for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
                    compare(
                        Lexer::Metapost,
                        "MetaPost interface",
                        text.as_bytes(),
                        mode,
                        options,
                    );
                }
            }
        }
    }
}

#[test]
fn metapost_long_word_and_invalid_interface_return() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    assert!(unsafe { notex_metapost_limits_return() });
}

#[test]
fn rebol_matches_original() {
    compare_fixtures(
        Lexer::Rebol,
        &[(
            "sample.r",
            b"Rebol []\nprint [\n  comment { a { b }\n   c }\n 16#{AABB} f8 \n]\n",
        )],
    );
}

#[test]
fn tal_and_tacl_match_original() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    let lines = [
        "?section one",
        "BEGIN BLOCK",
        "asm move r0, #1; end;",
        "!* documentation ! -- comment",
        "{* block-like }== line",
        "COMMENT annotation",
        "[ #builtin |label ^name $function nonreserved field.field @tag",
        "?command {$ region}\\",
        "command \"string\" 20.2",
        "END BLOCK ]",
    ];
    for lexer in [Lexer::Tal, Lexer::Tacl] {
        for ending in ["\r\n", "\n", "\r"] {
            let text = lines.join(ending);
            for options in 0..8 {
                for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
                    compare(
                        lexer,
                        "TAL/TACL mixed syntax",
                        text.as_bytes(),
                        mode,
                        options,
                    );
                }
            }
        }
    }
}

#[test]
fn structured_text_matches_original() {
    compare_fixtures(
        Lexer::Sttxt,
        &[("sample.st", b"FUNCTION_BLOCK demo\nVAR_INPUT\n x : INT;\nEND_VAR\nIF x >= 1 THEN\n x := SIN(x);\nEND_IF\nEND_FUNCTION_BLOCK\n")],
    );
}

#[test]
fn vb_and_vbscript_match_original() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    for (lexer, name, text) in [
        (
            Lexer::Vb,
            "AllStyles.vb",
            include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/vb/AllStyles.vb")).as_slice(),
        ),
        (
            Lexer::VbScript,
            "AllStyles.vbs",
            include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/vb/AllStyles.vbs")).as_slice(),
        ),
        (
            Lexer::Vb,
            "x.vb",
            include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/vb/x.vb")).as_slice(),
        ),
    ] {
        for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
            for options in 0..4 {
                compare(lexer, name, text, mode, options);
            }
        }
    }
}

#[test]
fn mssql_matches_original() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    let fixtures: &[(&str, &[u8])] = &[
        (
            "AllStyles.tsql",
            include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/mssql/AllStyles.tsql")),
        ),
        (
            "Issue87.tsql",
            include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/mssql/Issue87.tsql")),
        ),
        (
            "Issue90.tsql",
            include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/mssql/Issue90.tsql")),
        ),
        (
            "Various.tsql",
            include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/mssql/Various.tsql")),
        ),
    ];
    for &(name, text) in fixtures {
        for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
            for options in 0..8 {
                compare(Lexer::Mssql, name, text, mode, options);
            }
        }
    }
}

#[test]
fn cil_matches_original() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    let lines = [
        ".assembly hello {}",
        ".method public static void main() cil managed {",
        " IL_0000: ldstr \"hello\"",
        " 1bad: ldarg.0",
        " call void [mscorlib]System.Console::WriteLine(string)",
        " /* block",
        " comment */ ret",
        " \"first\\",
        " continued\"",
        " \"unfinished",
        "}",
    ];
    for ending in ["\r\n", "\n", "\r"] {
        let text = lines.join(ending);
        for options in 0..16 {
            for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
                compare(
                    Lexer::Cil,
                    "CIL styles and folds",
                    text.as_bytes(),
                    mode,
                    options,
                );
            }
        }
    }
}

#[test]
fn ada_matches_original() {
    compare_fixtures(
        Lexer::Ada,
        &[(
            "example.adb",
            b"procedure Demo is\nbegin\n <<Again>>\n V := 16#ff#;\n A := Vec'Length;\nend Demo;\n",
        )],
    );
}

#[test]
fn cpp_family_matches_original() {
    let fixtures: &[(&str, &[u8])] = &[
        (
            "C++ styles",
            include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/cpp/AllStyles.cxx")),
        ),
        (
            "C++ continuation",
            include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/cpp/55Continuation.cxx")),
        ),
        (
            "C++ preprocessor and folding",
            b"#define VALUE 5\n#if defined(VALUE) && VALUE*2==10\n#pragma region first\nclass A {\n/** outer\n @see A */ int x;\n};\n#pragma endregion\n#elif 0\nvoid y() {}\n#else\nint z;\n#endif\n",
        ),
    ];
    for lexer in [Lexer::Cpp, Lexer::CppNoCase] {
        compare_fixtures(lexer, fixtures);
        let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
        for flags in [0, 1, 2, 3, 7, 11, 19, 27] {
            for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
                compare(
                    lexer,
                    "fold options and explicit markers",
                    b"#if FEATURE\n//{\nint x; /* block\ncomment */\n//}\n// OPEN\n#else\n{ }\n#endif\n// CLOSE\n",
                    mode,
                    flags,
                );
            }
        }
    }
}

#[test]
fn cpp_macro_history_matches_original() {
    let lines = [
        "#define FUNCTION(a,b) ((a)+(b))",
        "#define EDITABLE \\",
        "  2 /* retained across a continuation */",
        "#if (FUNCTION(EDITABLE,3)==5) && defined(HAVE_COLOUR)",
        "int enabled;",
        "#elif defined(EDITABLE) && (FEATURE == 2)",
        "int alternative;",
        "#else",
        "int disabled;",
        "#endif",
        "#undef EDITABLE",
        "#define VALUE 9",
        "#ifdef VALUE",
        "#define LATER VALUE",
        "#if LATER != 9",
        "int hidden;",
        "#else",
        "int visible;",
        "#endif",
        "#endif",
        "#undef LATER",
        "#ifndef LATER",
        "const char *raw = R\"tag(one",
        "#if literal)tag\";",
        "#endif",
        "",
    ];
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    for lexer in [Lexer::Cpp, Lexer::CppNoCase] {
        for ending in ["\n", "\r\n"] {
            let text = lines.join(ending);
            for options in [3, 35, 67, 131, 259, 387] {
                for mode in [Mode::Whole, Mode::Lines, Mode::Partial, Mode::Edited] {
                    compare(
                        lexer,
                        "macro history and rescans",
                        text.as_bytes(),
                        mode,
                        options,
                    );
                }
            }
        }
    }
}

#[test]
fn html_family_matches_original() {
    let html: &[(&str, &[u8])] = &[
        (
            "HTML tags and attributes",
            include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/hypertext/x.html")),
        ),
        (
            "embedded JavaScript",
            include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/hypertext/Issue273JavaScript.html")),
        ),
        (
            "embedded language transitions",
            include_bytes!("fixtures/html-embedded.html"),
        ),
        (
            "mixed HTML and PHP",
            include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/hypertext/x.php")),
        ),
    ];
    compare_fixtures(Lexer::Html, html);
    compare_fixtures(
        Lexer::Xml,
        &[
            (
                "XML CDATA",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/hypertext/Issue365CDATA.xml")),
            ),
            (
                "XML SGML",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/hypertext/Issue272SGML.xml")),
            ),
        ],
    );
    compare_fixtures(
        Lexer::PhpScript,
        &[
            (
                "PHP numbers",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/hypertext/Issue20Numbers.php")),
            ),
            (
                "PHP strings",
                b"<?php\n$v = 'text';\necho \"hello $v\";\n?>\n",
            ),
        ],
    );
}

#[test]
fn html_family_property_matrix_matches_original() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    assert!(unsafe { notex_compare_html_lexer_family() });
}

#[test]
fn html_family_boundaries_match_original() {
    let content = concat!(
        "<?xml version='1.0'?>\n",
        "<!DOCTYPE node [<!ENTITY item '>'> <!ELEMENT node (#PCDATA)>]>\n",
        "<node valid='a' invalid=\"b\">\n",
        "  <![CDATA[<script>not a script</script> & item]]>\n",
        "  <!-- <ignored> --> &item; &#x20; &unfinished<other/>\n",
        "  <script>let sample = `text ${`nested ${1}`}`;\n",
        "    var re = /[a\\/]+/gi; /* comment */ </script>\n",
        "  <script language='vbscript'>Dim x\nREM comment\n</script>\n",
        "  <script language='python'>def sample():\n  return '''word'''\n</script>\n",
        "  <% if serve() { response = '%>'; } %>\n",
        "  {% if ready %}{{ user }}{% endif %}\n",
        "  <?php\n  $value = <<<TAG\n    {$item}\n  TAG;\n  echo $value;\n  ?>\n",
        "</node>\n",
    );
    let crlf = content.replace('\n', "\r\n");
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    for lexer in [Lexer::Html, Lexer::Xml, Lexer::PhpScript] {
        for input in [content, &crlf] {
            for options in [3, 11, 19, 35, 67, 131, 259, 419] {
                for mode in [Mode::Whole, Mode::Lines, Mode::Partial, Mode::Edited] {
                    compare(
                        lexer,
                        "markup and embedded boundaries",
                        input.as_bytes(),
                        mode,
                        options,
                    );
                }
            }
        }
    }
}

#[test]
fn python_matches_original() {
    compare_fixtures(
        Lexer::Python,
        &[
            (
                "Python styles",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/AllStyles.py")),
            ),
            (
                "Python formatted strings",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/f-strings.py")),
            ),
            (
                "Python template strings",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/t-strings.py")),
            ),
            (
                "Python soft keywords",
                include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/matchcase.py")),
            ),
        ],
    );
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    let text =
        b"def sample():\n\t a = f'{v # annotation\n}'\n    classified = 1\n\treturn classified\n";
    for options in [0, 9, 16, 25] {
        for mode in [Mode::Whole, Mode::Lines, Mode::Partial, Mode::Edited] {
            compare(
                Lexer::Python,
                "Python indentation and format options",
                text,
                mode,
                options,
            );
        }
    }
}

#[test]
fn python_property_matrix_matches_original() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    assert!(unsafe { notex_compare_python_options_reference() });
    for text in [
        include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/AllStyles.py")).as_slice(),
        include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/f-strings.py")).as_slice(),
        include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/matchcase.py")).as_slice(),
        include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/strings.py")).as_slice(),
        include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/t-strings.py")).as_slice(),
        include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/python/x.py")).as_slice(),
    ] {
        assert!(unsafe { notex_compare_python_reference(text.as_ptr().cast(), text.len()) });
    }
}

#[test]
fn scriptol_matches_original() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    let lines = [
        "class Demo",
        "  foo.bar = 1.5",
        "  x = 'quoted'",
        "  \"\"\"line",
        "  text\"\"\"",
        "  // comment",
        "  /* block",
        " comment */",
        "  if x",
        "    print 12",
    ];
    for ending in ["\r\n", "\n", "\r"] {
        let text = lines.join(ending);
        for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
            for options in 0..2 {
                compare(
                    Lexer::Scriptol,
                    "Scriptol styles and folds",
                    text.as_bytes(),
                    mode,
                    options,
                );
            }
        }
    }
}

#[test]
fn x12_matches_original() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    let fixtures: &[(&str, &[u8])] = &[
        (
            "x.x12",
            include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/x12/x.x12")),
        ),
        (
            "empty.x12",
            include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/x12/empty.x12")),
        ),
    ];
    for &(name, text) in fixtures {
        for mode in [Mode::Whole, Mode::Lines] {
            for options in 0..2 {
                compare(Lexer::X12, name, text, mode, options);
            }
        }
    }
}

#[test]
fn x12_truncated_and_partial_headers_return() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    let text = include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/x12/x.x12"));
    assert!(unsafe { notex_x12_partial_ranges_return(text.as_ptr().cast(), text.len()) });
}

#[test]
fn flagship_matches_original() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    let lines = [
        "PROCEDURE Main",
        "  local x := .t. .and. nil .or. .f.",
        "  x := { ^2020-01-02 }",
        "  /* @param ready */",
        "  // @return",
        "  # include <stdio.h>",
        "  # pragma begindump",
        "  int n = 1;",
        "  # pragma enddump",
        "  # pragma __cstream",
        "  char *s = \"x\";",
        "  # pragma __endtext",
        "  return",
    ];
    for ending in ["\r\n", "\n", "\r"] {
        let text = lines.join(ending);
        for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
            for options in 0..4 {
                compare(
                    Lexer::Flagship,
                    "FlagShip and Harbour",
                    text.as_bytes(),
                    mode,
                    options,
                );
            }
        }
    }
}

#[test]
fn tcl_matches_original() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    let fixtures: &[(&str, &[u8])] = &[
        ("x.tcl", include_bytes!(concat!(env!("NOTEX_UPSTREAM_DIR"), "/lexilla/test/examples/tcl/x.tcl"))),
        ("substitutions.tcl", b"## box\r\n # box\r\nproc foo {a} {\n    ::set x ${value}\r\n    puts \"text [set y] $name\"\n    set y $array($i,2)\r    set x -flag\n    #~ note\n}\n"),
    ];
    for &(name, text) in fixtures {
        for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
            for options in 0..4 {
                compare(Lexer::Tcl, name, text, mode, options);
            }
        }
    }
}

#[test]
fn a68k_matches_original() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    let lines = [
        r"macroName macro \1 \12, D1",
        r"label: ADD d0,d1 ; TODO FIXME todo",
        r"\local: ext a0 ; \brief words \param[x] last",
        r"\\@local: include 'quotes' ; \unknown",
        "  Move.L #123,%0101,$AB19 << 3 >> 2",
        "  dc.b \"doubled\"\"\" '\\'' ##$%4",
        r"  trap _symbol@z:foo. \9 ; FIXME\param after",
        r"  a0 EXT add + - * / # ( ) ~ & | , < > >",
        r"\\",
        "  dc.b \"é 한\" ; éTODO 🐈",
    ];
    let mixed = lines
        .iter()
        .enumerate()
        .fold(String::new(), |mut text, (index, line)| {
            text.push_str(line);
            text.push_str(["\r\n", "\n", "\r"][index % 3]);
            text
        });
    for text in [mixed.as_str(), "  dc.b 'unterminated", "", r"\\@"] {
        for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
            for options in 0..2 {
                compare(Lexer::A68k, "A68k assembly", text.as_bytes(), mode, options);
            }
        }
    }
}

#[test]
fn postscript_matches_original() {
    let _catalogue = CATALOGUE.lock().unwrap_or_else(|error| error.into_inner());
    let lines = [
        "%!PS-Adobe-3.0",
        "%%Title: fixture",
        "%%+ continuation",
        "/Name { moveto 1.2E-3 -0.5 16#FF 2#10 36#Z 2#2 0#0 }",
        "<< /key (text (nested)",
        r"continues) (escaped \( paren) >>",
        "<af56X> <~abv%~> [ //operator ] > )",
        "level1 level2 level3 rip user",
        "{ { 5 add",
        "} { 1 exch",
        "}",
        "}",
    ];
    let mixed = lines
        .iter()
        .enumerate()
        .fold(String::new(), |mut text, (index, line)| {
            text.push_str(line);
            text.push_str(["\r\n", "\n", "\r"][index % 3]);
            text
        });
    for text in [mixed.as_str(), "(unterminated\nstring", "<~truncated", ""] {
        for mode in [Mode::Whole, Mode::Lines, Mode::Partial] {
            for options in 0..32 {
                compare(
                    Lexer::Ps,
                    "PostScript operators and text",
                    text.as_bytes(),
                    mode,
                    options,
                );
            }
        }
    }
}

use std::{env, fs, path::Path};

pub fn build(repository: &Path, manifest: &Path, output: &Path) {
    if env::var_os("CARGO_FEATURE_NATIVE_LEXER_REFERENCE_TESTS").is_none() {
        return;
    }

    let _ = super::regex_policy_sources::prepare(repository, manifest, output);
    super::rust_regex_reference_sources::prepare(repository, manifest, output);
    super::scintilla_editor_dispatch_oracle::prepare(repository, output);
    super::lexer_derived_properties_sources::prepare_tests(repository,manifest,output);
    super::lexer_metadata_extras_sources::prepare_tests(repository,manifest,output);
    super::lexer_constructor_extras_sources::prepare_tests(repository,output);
    super::lexer_initial_style_sources::prepare_tests(repository,output);
    super::scintilla_editor_dispatch_math_sources::prepare_tests(repository,output);
    let category_original_batch22=super::lexer_support_remaining_sources::prepare_reference(repository,output);
    let undo_original_batch21=super::scintilla_undo_remaining_sources::prepare_reference(repository,output);
    let d2d_original_batch19=super::scintilla_windows_d2d_reference_sources::prepare(repository, output);
    let lexilla = repository.join("lexilla");
    let tests = lexilla.join("test");
    let harness = manifest.join("tests/native_lexer_reference.cxx");
    let html_harness = manifest.join("tests/native_html_lexer_reference.cxx");
    let python_harness = manifest.join("tests/native_python_lexer_reference.cxx");
    let unicode_harness = manifest.join("tests/native_unicode_reference.cxx");
    let case_harness = manifest.join("tests/native_case_reference.cxx");
    let brace_overlay_harness = manifest.join("tests/native_brace_overlay_reference.cxx");
    let cell_delete_lines_harness = manifest.join("tests/native_cell_delete_lines_reference.cxx");
    let cell_encoding_harness = manifest.join("tests/native_cell_encoding_reference.cxx");
    let cell_line_end_harness = manifest.join("tests/native_cell_line_end_reference.cxx");
    let cell_insert_lines_harness = manifest.join("tests/native_cell_insert_lines_reference.cxx");
    let cell_line_end_reset_harness =
        manifest.join("tests/native_cell_line_end_reset_reference.cxx");
    let change_history_harness = manifest.join("tests/native_change_history_reference.cxx");
    let character_harness = manifest.join("tests/native_character_reference.cxx");
    let byte_harness = manifest.join("tests/native_byte_reference.cxx");
    let lexilla_support_harness = manifest.join("tests/native_lexilla_support_reference.cxx");
    let lexilla_word_list_harness = manifest.join("tests/native_lexilla_word_list_reference.cxx");
    let lexer_base_harness = manifest.join("tests/native_lexer_base_reference.cxx");
    let lexer_access_harness = manifest.join("tests/native_lexer_access_reference.cxx");
    let lexer_options_harness = manifest.join("tests/native_lexer_options_reference.cxx");
    let character_set_harness = manifest.join("tests/native_character_set_reference.cxx");
    let shared_lexer_harness = manifest.join("tests/native_lexer_shared_reference.cxx");
    let regex_policy_harness = manifest.join("tests/native_regex_policy_reference.cxx");
    let cell_styles_harness = manifest.join("tests/native_cell_styles_reference.cxx");
    let line_index_harness = manifest.join("tests/native_line_index_reference.cxx");
    let line_vector_harness = manifest.join("tests/native_line_vector_reference.cxx");
    let cell_edit_harness = manifest.join("tests/native_cell_edit_reference.cxx");
    let edit_model_harness = manifest.join("tests/native_edit_model_reference.cxx");
    let edit_model_fixture = manifest.join("tests/edit_model_fixture.inc");
    let unique_string_harness = manifest.join("tests/native_unique_string_reference.cxx");
    let key_map_harness = manifest.join("tests/native_key_map_reference.cxx");
    let key_map_original_harness = manifest.join("tests/native_key_map_original.cxx");
    let regex_format_harness = manifest.join("tests/native_regex_format_reference.cxx");
    let view_style_harness = manifest.join("tests/native_view_style_reference.cxx");
    let view_style_fixture = manifest.join("tests/view_style_fixture.inc");
    let margin_view_harness = manifest.join("tests/native_margin_view_reference.cxx");
    let margin_view_fixture = manifest.join("tests/margin_view_fixture.inc");
    let cell_history_harness = manifest.join("tests/native_cell_history_reference.cxx");
    let cell_measure_harness = manifest.join("tests/native_cell_measure_reference.cxx");
    let cell_basic_harness = manifest.join("tests/native_cell_basic_reference.cxx");
    let cell_control_harness = manifest.join("tests/native_cell_control_reference.cxx");
    let cell_style_apply_harness = manifest.join("tests/native_cell_style_apply_reference.cxx");
    let document_brace_harness = manifest.join("tests/native_document_brace_reference.cxx");
    let document_brace_fixture = manifest.join("tests/document_brace_fixture.inc");
    let document_clock_harness = manifest.join("tests/native_document_clock_reference.cxx");
    let document_clock_fixture = manifest.join("tests/document_clock_fixture.inc");
    let base_policy_harness = manifest.join("tests/native_base_policy_reference.cxx");
    let base_policy_fixture = manifest.join("tests/base_policy_fixture.inc");
    let styled_harness = manifest.join("tests/native_edit_view_styled_reference.cxx");
    let styled_fixture = manifest.join("tests/edit_view_styled_fixture.inc");
    let base_extra_batch4_harness = manifest.join("tests/native_base_extra_reference.cxx");
    let line_tabs_batch4_harness = manifest.join("tests/native_line_tabs_reference.cxx");
    let lex_interface_batch4_harness = manifest.join("tests/native_lex_interface_reference.cxx");
    let document_styling_batch4_harness = manifest.join("tests/native_document_styling_reference.cxx");
    let document_watchers_batch4_harness = manifest.join("tests/native_document_watchers_reference.cxx");
    let document_mutation_batch4_harness = manifest.join("tests/native_document_mutation_reference.cxx");
    let document_undo_batch4_harness = manifest.join("tests/native_document_undo_reference.cxx");
    let document_annotations_batch4_harness = manifest.join("tests/native_document_annotations_reference.cxx");
    let document_configuration_batch4_harness = manifest.join("tests/native_document_configuration_reference.cxx");
    let document_markers_batch4_harness = manifest.join("tests/native_document_markers_reference.cxx");
    let split_vector_batch4_harness = manifest.join("tests/native_split_vector_reference.cxx");
    let partitioning_batch4_harness = manifest.join("tests/native_partitioning_reference.cxx");
    let edit_view_state_batch4_harness = manifest.join("tests/native_edit_view_state_reference.cxx");
    let edit_view_hit_batch4_harness = manifest.join("tests/native_edit_view_hit_reference.cxx");
    let edit_view_measure_batch4_harness = manifest.join("tests/native_edit_view_measure_reference.cxx");
    let edit_view_layout_batch4_harness = manifest.join("tests/native_edit_view_layout_reference.cxx");
    let container_run_styles_batch4_harness = manifest.join("tests/native_container_run_styles_reference.cxx");
    let batch4_fixture_0 = manifest.join("tests/base_extra_fixture.inc");
    let batch4_fixture_1 = manifest.join("tests/edit_view_state_fixture.inc");
    let batch4_fixture_2 = manifest.join("tests/edit_view_hit_fixture.inc");
    let batch4_fixture_3 = manifest.join("tests/edit_view_measure_fixture.inc");
    let batch4_fixture_4 = manifest.join("tests/edit_view_layout_fixture.inc");
    let line_layout_cache_batch5_harness = manifest.join("tests/native_line_layout_cache_reference.cxx");
    let document_ranges_batch5_harness = manifest.join("tests/native_document_ranges_reference.cxx");
    let document_sequence_batch5_harness = manifest.join("tests/native_document_sequence_reference.cxx");
    let edit_view_fill_batch5_harness = manifest.join("tests/native_edit_view_fill_reference.cxx");
    let editor_commands_batch5_harness = manifest.join("tests/native_editor_commands_reference.cxx");
    let regex_controller_batch5_harness = manifest.join("tests/native_regex_controller_reference.cxx");
    let fill_fixture = manifest.join("tests/edit_view_fill_fixture.inc");
    let line_layout_batch6_harness = manifest.join("tests/native_line_layout_reference.cxx");
    let document_character_policy_batch6_harness = manifest.join("tests/native_document_character_policy_reference.cxx");
    let document_indent_control_batch6_harness = manifest.join("tests/native_document_indent_control_reference.cxx");
    let editor_scroll_batch6_harness = manifest.join("tests/native_editor_scroll_reference.cxx");
    let editor_navigation_batch6_harness = manifest.join("tests/native_editor_navigation_reference.cxx");
    let edit_view_decoration_batch6_harness = manifest.join("tests/native_edit_view_decoration_reference.cxx");
    let edit_view_background_batch6_harness = manifest.join("tests/native_edit_view_background_reference.cxx");
    let line_layout_batch6_fixture = manifest.join("tests/line_layout_fixture.inc");
    let edit_view_decoration_batch6_fixture = manifest.join("tests/edit_view_decoration_fixture.inc");
    let edit_view_background_batch6_fixture = manifest.join("tests/edit_view_background_fixture.inc");
    let document_decode_policy_batch7_harness = manifest.join("tests/native_document_decode_policy_reference.cxx");
    let document_defaults_batch7_harness = manifest.join("tests/native_document_defaults_reference.cxx");
    let cell_types_batch7_harness = manifest.join("tests/native_cell_types_reference.cxx");
    let windows_policy_batch7_harness = manifest.join("tests/native_windows_policy_reference.cxx");
    let base_shell_batch7_harness = manifest.join("tests/native_base_shell_reference.cxx");
    let lex_state_batch7_harness = manifest.join("tests/native_lex_state_reference.cxx");
    let edit_view_selection_paint_batch7_harness = manifest.join("tests/native_edit_view_selection_paint_reference.cxx");
    let edit_view_line_batch7_harness = manifest.join("tests/native_edit_view_line_reference.cxx");
    let edit_view_guides_batch7_harness = manifest.join("tests/native_edit_view_guides_reference.cxx");
    let editor_caret_batch7_harness = manifest.join("tests/native_editor_caret_reference.cxx");
    let editor_selection_core_batch7_harness = manifest.join("tests/native_editor_selection_core_reference.cxx");
    let editor_positioning_batch7_harness = manifest.join("tests/native_editor_positioning_reference.cxx");
    let batch7_fixture_0 = manifest.join("tests/base_shell_fixture.inc");
    let batch7_fixture_1 = manifest.join("tests/lex_state_fixture.inc");
    let batch7_fixture_2 = manifest.join("tests/lex_state_declarations.inc");
    let batch7_fixture_3 = manifest.join("tests/lex_state_cases.inc");
    let batch7_fixture_4 = manifest.join("tests/edit_view_selection_paint_fixture.inc");
    let batch7_fixture_5 = manifest.join("tests/edit_view_line_fixture.inc");
    let batch7_fixture_6 = manifest.join("tests/edit_view_guides_fixture.inc");
    let base_calltip_batch8_harness = manifest.join("tests/native_base_calltip_reference.cxx");
    let windows_scroll_batch8_harness = manifest.join("tests/native_windows_scroll_reference.cxx");
    let windows_formats_batch8_harness = manifest.join("tests/native_windows_formats_reference.cxx");
    let editor_rectangular_batch8_harness = manifest.join("tests/native_editor_rectangular_reference.cxx");
    let edit_view_annotation_batch8_harness = manifest.join("tests/native_edit_view_annotation_reference.cxx");
    let edit_view_block_caret_batch8_harness = manifest.join("tests/native_edit_view_block_caret_reference.cxx");
    let batch8_fixture_0 = manifest.join("tests/base_calltip_fixture.inc");
    let batch8_fixture_1 = manifest.join("tests/edit_view_annotation_fixture.inc");
    let batch8_fixture_2 = manifest.join("tests/edit_view_block_caret_fixture.inc");
    let base_completion_start_batch9_harness = manifest.join("tests/native_base_completion_start_reference.cxx");
    let base_dispatch_batch9_harness = manifest.join("tests/native_base_dispatch_reference.cxx");
    let windows_drag_batch9_harness = manifest.join("tests/native_windows_drag_reference.cxx");
    let windows_drop_data_batch9_harness = manifest.join("tests/native_windows_drop_data_reference.cxx");
    let windows_clipboard_batch9_harness = manifest.join("tests/native_windows_clipboard_reference.cxx");
    let windows_paste_batch9_harness = manifest.join("tests/native_windows_paste_reference.cxx");
    let editor_input_batch9_harness = manifest.join("tests/native_editor_input_reference.cxx");
    let editor_indent_batch9_harness = manifest.join("tests/native_editor_indent_reference.cxx");
    let edit_view_carets_batch9_harness = manifest.join("tests/native_edit_view_carets_reference.cxx");
    let edit_view_eol_annotation_batch9_harness = manifest.join("tests/native_edit_view_eol_annotation_reference.cxx");
    let edit_view_fold_lines_batch9_harness = manifest.join("tests/native_edit_view_fold_lines_reference.cxx");
    let edit_view_indicator_rect_batch9_harness = manifest.join("tests/native_edit_view_indicator_rect_reference.cxx");
    let batch9_fixture_0 = manifest.join("tests/base_completion_start_fixture.inc");
    let batch9_fixture_1 = manifest.join("tests/base_dispatch_fixture.inc");
    let batch9_fixture_2 = manifest.join("tests/base_dispatch_messages.inc");
    let batch9_fixture_3 = manifest.join("tests/edit_view_carets_fixture.inc");
    let batch9_fixture_4 = manifest.join("tests/edit_view_eol_annotation_fixture.inc");
    let batch9_fixture_5 = manifest.join("tests/edit_view_fold_lines_fixture.inc");
    let batch9_fixture_6 = manifest.join("tests/edit_view_indicator_rect_fixture.inc");
    let representation_storage_batch10_harness = manifest.join("tests/native_representation_storage_reference.cxx");
    let windows_text_batch10_harness = manifest.join("tests/native_windows_text_reference.cxx");
    let editor_character_batch10_harness = manifest.join("tests/native_editor_character_reference.cxx");
    let edit_view_indicators_batch10_harness = manifest.join("tests/native_edit_view_indicators_reference.cxx");
    let edit_view_paint_batch10_harness = manifest.join("tests/native_edit_view_paint_reference.cxx");
    let editor_sort_batch10_harness = manifest.join("tests/native_editor_sort_reference.cxx");
    let batch10_fixture_0 = manifest.join("tests/edit_view_indicators_fixture.inc");
    let batch10_fixture_1 = manifest.join("tests/edit_view_paint_fixture.inc");
    let break_finder_batch11_harness = manifest.join("tests/native_break_finder_reference.cxx");
    let break_construct_batch11_harness = manifest.join("tests/native_break_construct_reference.cxx");
    let windows_input_tables_batch11_harness = manifest.join("tests/native_windows_input_tables_reference.cxx");
    let windows_ime_basic_batch11_harness = manifest.join("tests/native_windows_ime_basic_reference.cxx");
    let windows_ime_inline_batch11_harness = manifest.join("tests/native_windows_ime_inline_reference.cxx");
    let editor_pointer_batch11_harness = manifest.join("tests/native_editor_pointer_reference.cxx");
    let editor_mouse_batch11_harness = manifest.join("tests/native_editor_mouse_reference.cxx");
    let edit_view_print_batch11_harness = manifest.join("tests/native_edit_view_print_reference.cxx");
    let edit_view_eol_batch11_harness = manifest.join("tests/native_edit_view_eol_reference.cxx");
    let batch11_fixture_0 = manifest.join("tests/break_finder_fixture.inc");
    let batch11_fixture_1 = manifest.join("tests/break_construct_fixture.inc");
    let batch11_fixture_2 = manifest.join("tests/edit_view_print_fixture.inc");
    let batch11_fixture_3 = manifest.join("tests/edit_view_eol_fixture.inc");
    let windows_ime_reconvert_batch12_harness = manifest.join("tests/native_windows_ime_reconvert_reference.cxx");
    let windows_im_context_batch12_harness = manifest.join("tests/native_windows_im_context_reference.cxx");
    let windows_runtime_batch12_harness = manifest.join("tests/native_windows_runtime_reference.cxx");
    let document_transform_batch12_harness = manifest.join("tests/native_document_transform_reference.cxx");
    let document_helpers_batch12_harness = manifest.join("tests/native_document_helpers_reference.cxx");
    let document_eol_controller_batch12_harness = manifest.join("tests/native_document_eol_controller_reference.cxx");
    let document_guards_batch12_harness = manifest.join("tests/native_document_guards_reference.cxx");
    let document_column_controller_batch12_harness = manifest.join("tests/native_document_column_controller_reference.cxx");
    let editor_mouse_move_batch12_harness = manifest.join("tests/native_editor_mouse_move_reference.cxx");
    let editor_legacy_full_batch12_harness = manifest.join("tests/native_editor_legacy_full_reference.cxx");
    let editor_helpers_batch12_harness = manifest.join("tests/native_editor_helpers_reference.cxx");
    let editor_dispatch_batch12_harness = manifest.join("tests/native_editor_dispatch_reference.cxx");
    let edit_view_foreground_batch12_harness = manifest.join("tests/native_edit_view_foreground_reference.cxx");
    let view_defaults_batch12_harness = manifest.join("tests/native_view_defaults_reference.cxx");
    let batch12_fixture_0 = manifest.join("tests/edit_view_foreground_fixture.inc");
    let batch12_fixture_1 = manifest.join("tests/view_defaults_fixture.inc");
    let run_threads_batch13_harness = manifest.join("tests/native_run_threads_reference.cxx");
    let document_find_policy_batch13_harness = manifest.join("tests/native_document_find_policy_reference.cxx");
    let windows_caret_batch13_harness = manifest.join("tests/native_windows_caret_reference.cxx");
    let windows_cursor_batch13_harness = manifest.join("tests/native_windows_cursor_reference.cxx");
    let windows_bounds_batch13_harness = manifest.join("tests/native_windows_bounds_reference.cxx");
    let windows_codec_batch13_harness = manifest.join("tests/native_windows_codec_reference.cxx");
    let windows_fold_batch13_harness = manifest.join("tests/native_windows_fold_reference.cxx");
    let windows_com_batch13_harness = manifest.join("tests/native_windows_com_reference.cxx");
    let editor_viewport_batch13_harness = manifest.join("tests/native_editor_viewport_reference.cxx");
    let editor_policy_header_batch13_harness = manifest.join("tests/native_editor_policy_header_reference.cxx");
    let selection_text_batch13_harness = manifest.join("tests/native_selection_text_reference.cxx");
    let editor_transfer_batch13_harness = manifest.join("tests/native_editor_transfer_reference.cxx");
    let editor_viewport_batch13_fixture = manifest.join("tests/editor_viewport_fixture.inc");
    let windows_wheel_batch14_harness = manifest.join("tests/native_windows_wheel_reference.cxx");
    let windows_message_lifecycle_batch14_harness = manifest.join("tests/native_windows_message_lifecycle_reference.cxx");
    let windows_message_edit_batch14_harness = manifest.join("tests/native_windows_message_edit_reference.cxx");
    let windows_message_key_batch14_harness = manifest.join("tests/native_windows_message_key_reference.cxx");
    let windows_message_mouse_batch14_harness = manifest.join("tests/native_windows_message_mouse_reference.cxx");
    let windows_render_basic_batch14_harness = manifest.join("tests/native_windows_render_basic_reference.cxx");
    let windows_render_creation_batch14_harness = manifest.join("tests/native_windows_render_creation_reference.cxx");
    let editor_clipboard_batch14_harness = manifest.join("tests/native_editor_clipboard_reference.cxx");
    let editor_wrapping_batch14_harness = manifest.join("tests/native_editor_wrapping_reference.cxx");
    let editor_paint_batch14_harness = manifest.join("tests/native_editor_paint_reference.cxx");
    let editor_search_batch14_harness = manifest.join("tests/native_editor_search_reference.cxx");
    let editor_wrapping_batch14_fixture = manifest.join("tests/editor_wrapping_fixture.inc");
    let editor_paint_batch14_fixture = manifest.join("tests/editor_paint_fixture.inc");
    let windows_message_sci_batch15_harness = manifest.join("tests/native_windows_message_sci_reference.cxx");
    let windows_wnd_proc_batch15_harness = manifest.join("tests/native_windows_wnd_proc_reference.cxx");
    let windows_thunks_batch15_harness = manifest.join("tests/native_windows_thunks_reference.cxx");
    let windows_paint_batch15_harness = manifest.join("tests/native_windows_paint_reference.cxx");
    let editor_style_messages_batch15_harness = manifest.join("tests/native_editor_style_messages_reference.cxx");
    let editor_styling_batch15_harness = manifest.join("tests/native_editor_styling_reference.cxx");
    let editor_replace_batch15_harness = manifest.join("tests/native_editor_replace_reference.cxx");
    let editor_history_batch15_harness = manifest.join("tests/native_editor_history_reference.cxx");
    let editor_selection_messages_batch15_harness = manifest.join("tests/native_editor_selection_messages_reference.cxx");
    let editor_style_messages_batch15_fixture = manifest.join("tests/editor_style_messages_fixture.inc");
    let editor_styling_batch15_fixture = manifest.join("tests/editor_styling_fixture.inc");
    let windows_shell_batch16_harness = manifest.join("tests/native_windows_shell_reference.cxx");
    let windows_leaf_batch16_harness = manifest.join("tests/native_windows_leaf_reference.cxx");
    let windows_hanja_batch16_harness = manifest.join("tests/native_windows_hanja_reference.cxx");
    let windows_render_lifecycle_batch16_harness = manifest.join("tests/native_windows_render_lifecycle_reference.cxx");
    let windows_render_params_batch16_harness = manifest.join("tests/native_windows_render_params_reference.cxx");
    let editor_text_io_batch16_harness = manifest.join("tests/native_editor_text_io_reference.cxx");
    let editor_folding_batch16_harness = manifest.join("tests/native_editor_folding_reference.cxx");
    let editor_surface_geometry_batch16_harness = manifest.join("tests/native_editor_surface_geometry_reference.cxx");
    let editor_visibility_batch16_harness = manifest.join("tests/native_editor_visibility_reference.cxx");
    let editor_caret_view_batch16_harness = manifest.join("tests/native_editor_caret_view_reference.cxx");
    let editor_document_swap_batch16_harness = manifest.join("tests/native_editor_document_swap_reference.cxx");
    let editor_results_batch16_harness = manifest.join("tests/native_editor_results_reference.cxx");
    let batch16_fixture_0 = manifest.join("tests/editor_surface_geometry_fixture.inc");
    let batch16_fixture_1 = manifest.join("tests/editor_visibility_fixture.inc");
    let batch16_fixture_2 = manifest.join("tests/editor_caret_view_fixture.inc");
    let batch16_fixture_3 = manifest.join("tests/editor_document_swap_fixture.inc");
    let editor_defaults_batch17_harness = manifest.join("tests/native_editor_defaults_reference.cxx");
    let editor_hover_batch17_harness = manifest.join("tests/native_editor_hover_reference.cxx");
    let editor_notifications_batch17_harness = manifest.join("tests/native_editor_notifications_reference.cxx");
    let editor_modified_batch17_harness = manifest.join("tests/native_editor_modified_reference.cxx");
    let selection_header_batch17_harness = manifest.join("tests/native_selection_header_reference.cxx");
    let editor_remaining_state_batch17_harness = manifest.join("tests/native_editor_remaining_state_reference.cxx");
    let indicator_header_batch17_harness = manifest.join("tests/native_indicator_header_reference.cxx");
    let windows_surface_header_batch17_harness = manifest.join("tests/native_windows_surface_header_reference.cxx");
    let windows_gdi_state_batch17_harness = manifest.join("tests/native_windows_gdi_state_reference.cxx");
    let batch17_fixture_0 = manifest.join("tests/windows_gdi_state_fixture.inc");
    let sparse_vector_batch18_harness = manifest.join("tests/native_sparse_vector_reference.cxx");
    let elapsed_period_batch18_harness = manifest.join("tests/native_elapsed_period_reference.cxx");
    let core_character_headers_batch18_harness = manifest.join("tests/native_core_character_headers_reference.cxx");
    let listbox_items_batch18_harness = manifest.join("tests/native_listbox_items_reference.cxx");
    let listbox_geometry_batch18_harness = manifest.join("tests/native_listbox_geometry_reference.cxx");
    let listbox_measure_batch18_harness = manifest.join("tests/native_listbox_measure_reference.cxx");
    let listbox_draw_batch18_harness = manifest.join("tests/native_listbox_draw_reference.cxx");
    let listbox_window_batch18_harness = manifest.join("tests/native_listbox_window_reference.cxx");
    let windows_gdi_text_batch18_harness = manifest.join("tests/native_windows_gdi_text_reference.cxx");
    let windows_platform_dpi_batch18_harness = manifest.join("tests/native_windows_platform_dpi_reference.cxx");
    let batch18_fixture_0 = manifest.join("tests/windows_gdi_text_fixture.inc");
    let small_state_headers_batch19_harness = manifest.join("tests/native_small_state_headers_reference.cxx");
    let call_tip_control_batch19_harness = manifest.join("tests/native_call_tip_control_reference.cxx");
    let style_font_defaults_batch19_harness = manifest.join("tests/native_style_font_defaults_reference.cxx");
    let scaled_vector_control_batch19_harness = manifest.join("tests/native_scaled_vector_control_reference.cxx");
    let adapter_selectors_batch19_harness = manifest.join("tests/native_adapter_selectors_reference.cxx");
    let change_stack_control_batch19_harness = manifest.join("tests/native_change_stack_control_reference.cxx");
    let annotations_controller_batch19_harness = manifest.join("tests/native_annotations_controller_reference.cxx");
    let autocomplete_controller_batch19_harness = manifest.join("tests/native_autocomplete_controller_reference.cxx");
    let listbox_lifecycle_batch19_harness = manifest.join("tests/native_listbox_lifecycle_reference.cxx");
    let windows_gdi_draw_batch19_harness = manifest.join("tests/native_windows_gdi_draw_reference.cxx");
    let windows_d2d_state_batch19_harness = manifest.join("tests/native_windows_d2d_state_reference.cxx");
    let windows_d2d_draw_batch19_harness = manifest.join("tests/native_windows_d2d_draw_reference.cxx");
    let windows_platform_resources_batch19_harness = manifest.join("tests/native_windows_platform_resources_reference.cxx");
    let windows_platform_geometry_batch19_harness = manifest.join("tests/native_windows_platform_geometry_reference.cxx");
    let batch19_fixture_0 = manifest.join("tests/windows_d2d_state_fixture.inc");
    let batch19_fixture_1 = manifest.join("tests/windows_gdi_draw_sdk_fixture.inc");
    let batch19_fixture_2 = manifest.join("tests/windows_d2d_draw_sdk_fixture.inc");
    let gdi_original_batch19=manifest.join("tests/windows_gdi_draw_original.cxx");
    let change_log_control_batch20_harness = manifest.join("tests/native_change_log_control_reference.cxx");
    let change_log_sequence_batch20_harness = manifest.join("tests/native_change_log_sequence_reference.cxx");
    let images_controller_batch20_harness = manifest.join("tests/native_images_controller_reference.cxx");
    let unicode_trim_control_batch20_harness = manifest.join("tests/native_unicode_trim_control_reference.cxx");
    let storage_adapter_control_batch20_harness = manifest.join("tests/native_storage_adapter_control_reference.cxx");
    let line_storage_control_batch20_harness = manifest.join("tests/native_line_storage_control_reference.cxx");
    let undo_append_control_batch20_harness = manifest.join("tests/native_undo_append_control_reference.cxx");
    let windows_d2d_bitmap_batch20_harness = manifest.join("tests/native_windows_d2d_bitmap_reference.cxx");
    let windows_d2d_text_batch20_harness = manifest.join("tests/native_windows_d2d_text_reference.cxx");
    let windows_d2d_clusters_batch20_harness = manifest.join("tests/native_windows_d2d_clusters_reference.cxx");
    let windows_d2d_font_batch20_harness = manifest.join("tests/native_windows_d2d_font_reference.cxx");
    let windows_d2d_blob_batch20_harness = manifest.join("tests/native_windows_d2d_blob_reference.cxx");
    let windows_d2d_layout_batch20_harness = manifest.join("tests/native_windows_d2d_layout_reference.cxx");
    let geometry_header_batch20_harness = manifest.join("tests/native_geometry_header_reference.cxx");
    let windows_platform_cursor_batch20_harness = manifest.join("tests/native_windows_platform_cursor_reference.cxx");
    let windows_cursor_policy_batch20_harness = manifest.join("tests/native_windows_cursor_policy_reference.cxx");
    let editor_ensure_visible_batch20_harness = manifest.join("tests/native_editor_ensure_visible_reference.cxx");
    let lexer_adapter_policy_batch20_harness = manifest.join("tests/native_lexer_adapter_policy_reference.cxx");
    let cpp_adapter_policy_batch20_harness = manifest.join("tests/native_cpp_adapter_policy_reference.cxx");
    let batch20_fixture_0 = manifest.join("tests/images_controller_class_fixture.inc");
    let batch20_fixture_1 = manifest.join("tests/windows_d2d_clusters_fixture.inc");
    let loader_cache_batch20_harness=manifest.join("tests/native_loader_cache_control_reference.cxx");
    let document_boundary_control_batch21_harness=manifest.join("tests/native_document_boundary_control_reference.cxx");
    let run_adapter_control_batch21_harness=manifest.join("tests/native_run_adapter_control_reference.cxx");
    let per_line_markers_batch21_harness=manifest.join("tests/native_per_line_markers_reference.cxx");
    let per_line_int_control_batch21_harness=manifest.join("tests/native_per_line_int_control_reference.cxx");
    let per_line_annotation_control_batch21_harness=manifest.join("tests/native_per_line_annotation_control_reference.cxx");
    let windows_d2d_global_batch21_harness=manifest.join("tests/native_windows_d2d_global_reference.cxx");
    let windows_d2d_loader_batch21_harness=manifest.join("tests/native_windows_d2d_loader_reference.cxx");
    let undo_remaining_batch21_harness=manifest.join("tests/native_undo_remaining_reference.cxx");
    let marker_drawing_batch21_harness=manifest.join("tests/native_marker_drawing_reference.cxx");
    let engine_defaults_batch21_harness=manifest.join("tests/native_engine_defaults_reference.cxx");
    let engine_pointer_batch21_harness=manifest.join("tests/native_engine_pointer_reference.cxx");
    let engine_selectors_batch21_harness=manifest.join("tests/native_engine_selectors_reference.cxx");
    let lexer_inline_batch21_harness=manifest.join("tests/native_lexer_inline_reference.cxx");
    let lexer_base_controller_batch21_harness=manifest.join("tests/native_lexer_base_controller_reference.cxx");
    let view_constructor_batch21_harness=manifest.join("tests/native_view_constructor_reference.cxx");
    let position_residual_batch21_harness=manifest.join("tests/native_position_residual_reference.cxx");
    let document_small_batch21_harness=manifest.join("tests/native_document_small_reference.cxx");
    let selection_defaults_batch21_harness=manifest.join("tests/native_selection_defaults_reference.cxx");
    let lexer_keyword_extra_batch21_harness=manifest.join("tests/native_lexer_keyword_extra_reference.cxx");
    let batch21_fixture_0=manifest.join("tests/windows_d2d_global_fixture.inc");
    let batch21_fixture_1=manifest.join("tests/position_residual_fixture.inc");
    let wrap_adapter_batch22_harness=manifest.join("tests/native_wrap_adapter_reference.cxx");
    let lexer_span_batch22_harness=manifest.join("tests/native_lexer_span_reference.cxx");
    let lexer_tail_batch22_harness=manifest.join("tests/native_lexer_tail_reference.cxx");
    let lexer_front_batch22_harness=manifest.join("tests/native_lexer_front_reference.cxx");
    let lexer_front_helpers_batch22_harness=manifest.join("tests/native_lexer_front_helpers_reference.cxx");
    let lexer_derived_properties_batch22_harness=manifest.join("tests/native_lexer_derived_properties_reference.cxx");
    let lexer_getter_batch22_harness=manifest.join("tests/native_lexer_getter_reference.cxx");
    let lexer_metadata_extras_batch22_harness=manifest.join("tests/native_lexer_metadata_extras_reference.cxx");
    let lexer_support_remaining_batch22_harness=manifest.join("tests/native_lexer_support_remaining_reference.cxx");
    let lexer_substyles_control_batch22_harness=manifest.join("tests/native_lexer_substyles_control_reference.cxx");
    let lexer_front_defaults_batch22_harness=manifest.join("tests/native_lexer_front_defaults_reference.cxx");
    let batch22_fixture_0=manifest.join("tests/wrap_adapter_fixture.inc");
    let batch22_fixture_1=manifest.join("tests/lexer_tail_fixture.inc");
    let batch22_fixture_2=manifest.join("tests/lexer_tail_cases.inc");
    let batch22_fixture_3=manifest.join("tests/lexer_tail_flag_cases.inc");
    let batch22_fixture_4=manifest.join("tests/lexer_front_fixture.inc");
    let batch22_fixture_5=manifest.join("tests/lexer_front_cases.inc");
    let batch22_fixture_6=manifest.join("tests/lexer_getter_fixture.inc");
    let lexer_sparse_control_batch23_harness=manifest.join("tests/native_lexer_sparse_control_reference.cxx");
    let lexer_constructor_extras_batch23_harness=manifest.join("tests/native_lexer_constructor_extras_reference.cxx");
    let lexer_initial_style_batch23_harness=manifest.join("tests/native_lexer_initial_style_reference.cxx");
    let document_count_stream_batch23_harness=manifest.join("tests/native_document_count_stream_reference.cxx");
    let editor_dispatch_math_batch23_harness=manifest.join("tests/native_editor_dispatch_math_reference.cxx");
    let cell_position_residual_batch23_harness=manifest.join("tests/native_cell_position_residual_reference.cxx");
    let document_last_child_control_batch23_harness=manifest.join("tests/native_document_last_child_control_reference.cxx");
    let cell_position_residual_fixture=manifest.join("tests/cell_position_residual_fixture.inc");
    let run_styles_harness = manifest.join("tests/native_run_styles_reference.cxx");
    let scaled_vector_harness = manifest.join("tests/native_scaled_vector_reference.cxx");
    let selection_harness = manifest.join("tests/native_selection_reference.cxx");
    let undo_policy_harness = manifest.join("tests/native_undo_policy_reference.cxx");
    let contraction_harness = manifest.join("tests/native_contraction_reference.cxx");
    let dbcs_harness = manifest.join("tests/native_dbcs_reference.cxx");
    let decoration_harness = manifest.join("tests/native_decoration_reference.cxx");
    let document_segments_harness = manifest.join("tests/native_document_segments_reference.cxx");
    let document_character_before_harness =
        manifest.join("tests/native_document_character_before_reference.cxx");
    let document_decode_harness = manifest.join("tests/native_document_decode_reference.cxx");
    let document_count_harness = manifest.join("tests/native_document_count_reference.cxx");
    let document_columns_harness = manifest.join("tests/native_document_columns_reference.cxx");
    let document_convert_eols_harness =
        manifest.join("tests/native_document_convert_eols_reference.cxx");
    let document_eol_harness = manifest.join("tests/native_document_eol_reference.cxx");
    let document_find_harness = manifest.join("tests/native_document_find_reference.cxx");
    let document_boundary_find_harness =
        manifest.join("tests/native_document_boundary_find_reference.cxx");
    let document_folded_find_harness =
        manifest.join("tests/native_document_folded_find_reference.cxx");
    let document_backspace_harness = manifest.join("tests/native_document_backspace_reference.cxx");
    let document_indent_harness = manifest.join("tests/native_document_indent_reference.cxx");
    let document_legacy_find_harness =
        manifest.join("tests/native_document_legacy_find_reference.cxx");
    let document_paragraph_harness = manifest.join("tests/native_document_paragraph_reference.cxx");
    let document_position_harness = manifest.join("tests/native_document_position_reference.cxx");
    let document_word_part_harness = manifest.join("tests/native_document_word_part_reference.cxx");
    let document_last_child_harness =
        manifest.join("tests/native_document_last_child_reference.cxx");
    let document_fold_highlight_harness =
        manifest.join("tests/native_document_fold_highlight_reference.cxx");
    let document_word_class_harness =
        manifest.join("tests/native_document_word_class_reference.cxx");
    let document_word_move_harness = manifest.join("tests/native_document_word_move_reference.cxx");
    let document_trim_harness = manifest.join("tests/native_document_trim_reference.cxx");
    let fold_marker_harness = manifest.join("tests/native_fold_marker_reference.cxx");
    let fold_stroke_harness = manifest.join("tests/native_fold_stroke_reference.cxx");
    let line_markers_harness = manifest.join("tests/native_line_markers_reference.cxx");
    let annotations_harness = manifest.join("tests/native_annotations_reference.cxx");
    let annotation_runs_harness = manifest.join("tests/native_annotation_runs_reference.cxx");
    let annotation_width_harness = manifest.join("tests/native_annotation_width_reference.cxx");
    let multiline_annotation_harness =
        manifest.join("tests/native_multiline_annotation_reference.cxx");
    let line_levels_harness = manifest.join("tests/native_line_levels_reference.cxx");
    let geometry_harness = manifest.join("tests/native_geometry_reference.cxx");
    let images_harness = manifest.join("tests/native_images_reference.cxx");
    let indicator_harness = manifest.join("tests/native_indicator_reference.cxx");
    let style_harness = manifest.join("tests/native_style_reference.cxx");
    let autocomplete_harness = manifest.join("tests/native_autocomplete_reference.cxx");
    let call_tip_harness = manifest.join("tests/native_call_tip_reference.cxx");
    let position_cache_harness = manifest.join("tests/native_position_cache_reference.cxx");
    let edit_caret_harness = manifest.join("tests/native_edit_caret_reference.cxx");
    let editor_case_edit_harness = manifest.join("tests/native_editor_case_edit_reference.cxx");
    let editor_line_reverse_harness =
        manifest.join("tests/native_editor_line_reverse_reference.cxx");
    let editor_line_transpose_harness =
        manifest.join("tests/native_editor_line_transpose_reference.cxx");
    let editor_line_selection_harness =
        manifest.join("tests/native_editor_line_selection_reference.cxx");
    let editor_margin_line_selection_harness =
        manifest.join("tests/native_editor_margin_line_selection_reference.cxx");
    let editor_word_selection_harness =
        manifest.join("tests/native_editor_word_selection_reference.cxx");
    let editor_delete_word_line_harness =
        manifest.join("tests/native_editor_delete_word_line_reference.cxx");
    let editor_lines_join_harness = manifest.join("tests/native_editor_lines_join_reference.cxx");
    let editor_lines_split_harness = manifest.join("tests/native_editor_lines_split_reference.cxx");
    let editor_move_lines_harness = manifest.join("tests/native_editor_move_lines_reference.cxx");
    let editor_rectangular_paste_harness =
        manifest.join("tests/native_editor_rectangular_paste_reference.cxx");
    let eol_badge_harness = manifest.join("tests/native_eol_badge_reference.cxx");
    let subline_lookup_harness = manifest.join("tests/native_subline_lookup_reference.cxx");
    let view_caret_harness = manifest.join("tests/native_view_caret_reference.cxx");
    let wrap_marker_harness = manifest.join("tests/native_wrap_marker_reference.cxx");
    let line_wrap_harness = manifest.join("tests/native_line_wrap_reference.cxx");
    let x_positions_harness = manifest.join("tests/native_x_positions_reference.cxx");
    let representations_harness = manifest.join("tests/native_representations_reference.cxx");
    let unicode_original = repository.join("scintilla/src/UniConversion.cxx");
    let case_original = repository.join("scintilla/src/CaseConvert.cxx");
    let change_history_original = repository.join("scintilla/src/ChangeHistory.cxx");
    let character_original = repository.join("scintilla/src/CharacterCategoryMap.cxx");
    let run_styles_original = repository.join("scintilla/src/RunStyles.cxx");
    let undo_original = repository.join("scintilla/src/UndoHistory.cxx");
    let selection_original = repository.join("scintilla/src/Selection.cxx");
    let contraction_original = repository.join("scintilla/src/ContractionState.cxx");
    let dbcs_original = repository.join("scintilla/src/DBCS.cxx");
    let decoration_original = repository.join("scintilla/src/Decoration.cxx");
    let line_marker_original = repository.join("scintilla/src/LineMarker.cxx");
    let per_line_original = repository.join("scintilla/src/PerLine.cxx");
    let geometry_original = repository.join("scintilla/src/Geometry.cxx");
    let images_original = repository.join("scintilla/src/XPM.cxx");
    let indicator_original = repository.join("scintilla/src/Indicator.cxx");
    let style_original = repository.join("scintilla/src/Style.cxx");
    let autocomplete_original = repository.join("scintilla/src/AutoComplete.cxx");
    let call_tip_original = repository.join("scintilla/src/CallTip.cxx");
    let string_original = repository.join("scintilla/src/UniqueString.cxx");
    let byte_originals = ["CharClassify.cxx", "CaseFolder.cxx", "CharacterType.cxx"]
        .map(|file| repository.join("scintilla/src").join(file));
    let document = tests.join("TestDocument.cxx");
    for source in [
        &harness,
        &html_harness,
        &python_harness,
        &unicode_harness,
        &case_harness,
        &brace_overlay_harness,
        &cell_delete_lines_harness,
        &cell_encoding_harness,
        &cell_line_end_harness,
        &cell_insert_lines_harness,
        &cell_line_end_reset_harness,
        &change_history_harness,
        &character_harness,
        &byte_harness,
        &lexilla_support_harness,
        &lexilla_word_list_harness,
        &lexer_base_harness,
        &lexer_access_harness,
        &lexer_options_harness,
        &character_set_harness,
        &shared_lexer_harness,
        &regex_policy_harness,
        &cell_styles_harness,
        &line_index_harness,
        &line_vector_harness,
        &cell_edit_harness,
        &edit_model_harness,
        &edit_model_fixture,
        &unique_string_harness,
        &key_map_harness,
        &key_map_original_harness,
        &regex_format_harness,
        &view_style_harness,
        &view_style_fixture,
        &margin_view_harness,
        &margin_view_fixture,
        &cell_history_harness,
        &cell_measure_harness,
        &cell_basic_harness,
        &cell_control_harness,
        &cell_style_apply_harness,
        &document_brace_harness,
        &document_brace_fixture,
        &document_clock_harness,
        &document_clock_fixture,
        &base_policy_harness,
        &base_policy_fixture,
        &styled_harness,
        &styled_fixture,
        &base_extra_batch4_harness,
        &line_tabs_batch4_harness,
        &lex_interface_batch4_harness,
        &document_styling_batch4_harness,
        &document_watchers_batch4_harness,
        &document_mutation_batch4_harness,
        &document_undo_batch4_harness,
        &document_annotations_batch4_harness,
        &document_configuration_batch4_harness,
        &document_markers_batch4_harness,
        &split_vector_batch4_harness,
        &partitioning_batch4_harness,
        &edit_view_state_batch4_harness,
        &edit_view_hit_batch4_harness,
        &edit_view_measure_batch4_harness,
        &edit_view_layout_batch4_harness,
        &container_run_styles_batch4_harness,
        &batch4_fixture_0,
        &batch4_fixture_1,
        &batch4_fixture_2,
        &batch4_fixture_3,
        &batch4_fixture_4,
        &line_layout_cache_batch5_harness,
        &document_ranges_batch5_harness,
        &document_sequence_batch5_harness,
        &edit_view_fill_batch5_harness,
        &editor_commands_batch5_harness,
        &regex_controller_batch5_harness,
        &fill_fixture,
        &line_layout_batch6_harness,
        &document_character_policy_batch6_harness,
        &document_indent_control_batch6_harness,
        &editor_scroll_batch6_harness,
        &editor_navigation_batch6_harness,
        &edit_view_decoration_batch6_harness,
        &edit_view_background_batch6_harness,
        &line_layout_batch6_fixture,
        &edit_view_decoration_batch6_fixture,
        &edit_view_background_batch6_fixture,
        &document_decode_policy_batch7_harness,
        &document_defaults_batch7_harness,
        &cell_types_batch7_harness,
        &windows_policy_batch7_harness,
        &base_shell_batch7_harness,
        &lex_state_batch7_harness,
        &edit_view_selection_paint_batch7_harness,
        &edit_view_line_batch7_harness,
        &edit_view_guides_batch7_harness,
        &editor_caret_batch7_harness,
        &editor_selection_core_batch7_harness,
        &editor_positioning_batch7_harness,
        &batch7_fixture_0,
        &batch7_fixture_1,
        &batch7_fixture_2,
        &batch7_fixture_3,
        &batch7_fixture_4,
        &batch7_fixture_5,
        &batch7_fixture_6,
        &base_calltip_batch8_harness,
        &windows_scroll_batch8_harness,
        &windows_formats_batch8_harness,
        &editor_rectangular_batch8_harness,
        &edit_view_annotation_batch8_harness,
        &edit_view_block_caret_batch8_harness,
        &batch8_fixture_0,
        &batch8_fixture_1,
        &batch8_fixture_2,
        &base_completion_start_batch9_harness,
        &base_dispatch_batch9_harness,
        &windows_drag_batch9_harness,
        &windows_drop_data_batch9_harness,
        &windows_clipboard_batch9_harness,
        &windows_paste_batch9_harness,
        &editor_input_batch9_harness,
        &editor_indent_batch9_harness,
        &edit_view_carets_batch9_harness,
        &edit_view_eol_annotation_batch9_harness,
        &edit_view_fold_lines_batch9_harness,
        &edit_view_indicator_rect_batch9_harness,
        &batch9_fixture_0,
        &batch9_fixture_1,
        &batch9_fixture_2,
        &batch9_fixture_3,
        &batch9_fixture_4,
        &batch9_fixture_5,
        &batch9_fixture_6,
        &representation_storage_batch10_harness,
        &windows_text_batch10_harness,
        &editor_character_batch10_harness,
        &edit_view_indicators_batch10_harness,
        &edit_view_paint_batch10_harness,
        &editor_sort_batch10_harness,
        &batch10_fixture_0,
        &batch10_fixture_1,
        &break_finder_batch11_harness,
        &break_construct_batch11_harness,
        &windows_input_tables_batch11_harness,
        &windows_ime_basic_batch11_harness,
        &windows_ime_inline_batch11_harness,
        &editor_pointer_batch11_harness,
        &editor_mouse_batch11_harness,
        &edit_view_print_batch11_harness,
        &edit_view_eol_batch11_harness,
        &batch11_fixture_0,
        &batch11_fixture_1,
        &batch11_fixture_2,
        &batch11_fixture_3,
        &windows_ime_reconvert_batch12_harness,
        &windows_im_context_batch12_harness,
        &windows_runtime_batch12_harness,
        &document_transform_batch12_harness,
        &document_helpers_batch12_harness,
        &document_eol_controller_batch12_harness,
        &document_guards_batch12_harness,
        &document_column_controller_batch12_harness,
        &editor_mouse_move_batch12_harness,
        &editor_legacy_full_batch12_harness,
        &editor_helpers_batch12_harness,
        &editor_dispatch_batch12_harness,
        &edit_view_foreground_batch12_harness,
        &view_defaults_batch12_harness,
        &batch12_fixture_0,
        &batch12_fixture_1,
        &run_threads_batch13_harness,
        &document_find_policy_batch13_harness,
        &windows_caret_batch13_harness,
        &windows_cursor_batch13_harness,
        &windows_bounds_batch13_harness,
        &windows_codec_batch13_harness,
        &windows_fold_batch13_harness,
        &windows_com_batch13_harness,
        &editor_viewport_batch13_harness,
        &editor_policy_header_batch13_harness,
        &selection_text_batch13_harness,
        &editor_transfer_batch13_harness,
        &editor_viewport_batch13_fixture,
        &windows_wheel_batch14_harness,
        &windows_message_lifecycle_batch14_harness,
        &windows_message_edit_batch14_harness,
        &windows_message_key_batch14_harness,
        &windows_message_mouse_batch14_harness,
        &windows_render_basic_batch14_harness,
        &windows_render_creation_batch14_harness,
        &editor_clipboard_batch14_harness,
        &editor_wrapping_batch14_harness,
        &editor_paint_batch14_harness,
        &editor_search_batch14_harness,
        &editor_wrapping_batch14_fixture,
        &editor_paint_batch14_fixture,
        &windows_message_sci_batch15_harness,
        &windows_wnd_proc_batch15_harness,
        &windows_thunks_batch15_harness,
        &windows_paint_batch15_harness,
        &editor_style_messages_batch15_harness,
        &editor_styling_batch15_harness,
        &editor_replace_batch15_harness,
        &editor_history_batch15_harness,
        &editor_selection_messages_batch15_harness,
        &editor_style_messages_batch15_fixture,
        &editor_styling_batch15_fixture,
        &windows_shell_batch16_harness,
        &windows_leaf_batch16_harness,
        &windows_hanja_batch16_harness,
        &windows_render_lifecycle_batch16_harness,
        &windows_render_params_batch16_harness,
        &editor_text_io_batch16_harness,
        &editor_folding_batch16_harness,
        &editor_surface_geometry_batch16_harness,
        &editor_visibility_batch16_harness,
        &editor_caret_view_batch16_harness,
        &editor_document_swap_batch16_harness,
        &editor_results_batch16_harness,
        &batch16_fixture_0,
        &batch16_fixture_1,
        &batch16_fixture_2,
        &batch16_fixture_3,
        &editor_defaults_batch17_harness,
        &editor_hover_batch17_harness,
        &editor_notifications_batch17_harness,
        &editor_modified_batch17_harness,
        &selection_header_batch17_harness,
        &editor_remaining_state_batch17_harness,
        &indicator_header_batch17_harness,
        &windows_surface_header_batch17_harness,
        &windows_gdi_state_batch17_harness,
        &batch17_fixture_0,
        &sparse_vector_batch18_harness,
        &elapsed_period_batch18_harness,
        &core_character_headers_batch18_harness,
        &listbox_items_batch18_harness,
        &listbox_geometry_batch18_harness,
        &listbox_measure_batch18_harness,
        &listbox_draw_batch18_harness,
        &listbox_window_batch18_harness,
        &windows_gdi_text_batch18_harness,
        &windows_platform_dpi_batch18_harness,
        &batch18_fixture_0,
        &small_state_headers_batch19_harness,
        &call_tip_control_batch19_harness,
        &style_font_defaults_batch19_harness,
        &scaled_vector_control_batch19_harness,
        &adapter_selectors_batch19_harness,
        &change_stack_control_batch19_harness,
        &annotations_controller_batch19_harness,
        &autocomplete_controller_batch19_harness,
        &listbox_lifecycle_batch19_harness,
        &windows_gdi_draw_batch19_harness,
        &windows_d2d_state_batch19_harness,
        &windows_d2d_draw_batch19_harness,
        &windows_platform_resources_batch19_harness,
        &windows_platform_geometry_batch19_harness,
        &batch19_fixture_0,
        &batch19_fixture_1,
        &batch19_fixture_2,
        &gdi_original_batch19,
        &change_log_control_batch20_harness,
        &change_log_sequence_batch20_harness,
        &images_controller_batch20_harness,
        &unicode_trim_control_batch20_harness,
        &storage_adapter_control_batch20_harness,
        &line_storage_control_batch20_harness,
        &undo_append_control_batch20_harness,
        &windows_d2d_bitmap_batch20_harness,
        &windows_d2d_text_batch20_harness,
        &windows_d2d_clusters_batch20_harness,
        &windows_d2d_font_batch20_harness,
        &windows_d2d_blob_batch20_harness,
        &windows_d2d_layout_batch20_harness,
        &geometry_header_batch20_harness,
        &windows_platform_cursor_batch20_harness,
        &windows_cursor_policy_batch20_harness,
        &editor_ensure_visible_batch20_harness,
        &lexer_adapter_policy_batch20_harness,
        &cpp_adapter_policy_batch20_harness,
        &batch20_fixture_0,
        &batch20_fixture_1,
        &loader_cache_batch20_harness,
        &document_boundary_control_batch21_harness,
        &run_adapter_control_batch21_harness,
        &per_line_markers_batch21_harness,
        &per_line_int_control_batch21_harness,
        &per_line_annotation_control_batch21_harness,
        &windows_d2d_global_batch21_harness,
        &windows_d2d_loader_batch21_harness,
        &undo_remaining_batch21_harness,
        &marker_drawing_batch21_harness,
        &engine_defaults_batch21_harness,
        &engine_pointer_batch21_harness,
        &engine_selectors_batch21_harness,
        &lexer_inline_batch21_harness,
        &lexer_base_controller_batch21_harness,
        &view_constructor_batch21_harness,
        &position_residual_batch21_harness,
        &document_small_batch21_harness,
        &selection_defaults_batch21_harness,
        &lexer_keyword_extra_batch21_harness,
        &batch21_fixture_0,
        &batch21_fixture_1,
        &wrap_adapter_batch22_harness,
        &lexer_span_batch22_harness,
        &lexer_tail_batch22_harness,
        &lexer_front_batch22_harness,
        &lexer_front_helpers_batch22_harness,
        &lexer_derived_properties_batch22_harness,
        &lexer_getter_batch22_harness,
        &lexer_metadata_extras_batch22_harness,
        &lexer_support_remaining_batch22_harness,
        &lexer_substyles_control_batch22_harness,
        &lexer_front_defaults_batch22_harness,
        &batch22_fixture_0,
        &batch22_fixture_1,
        &batch22_fixture_2,
        &batch22_fixture_3,
        &batch22_fixture_4,
        &batch22_fixture_5,
        &batch22_fixture_6,
        &lexer_sparse_control_batch23_harness,
        &lexer_constructor_extras_batch23_harness,
        &lexer_initial_style_batch23_harness,
        &document_count_stream_batch23_harness,
        &editor_dispatch_math_batch23_harness,
        &cell_position_residual_batch23_harness,
        &document_last_child_control_batch23_harness,
        &cell_position_residual_fixture,
        &run_styles_harness,
        &scaled_vector_harness,
        &selection_harness,
        &undo_policy_harness,
        &contraction_harness,
        &dbcs_harness,
        &decoration_harness,
        &document_segments_harness,
        &document_decode_harness,
        &document_character_before_harness,
        &document_count_harness,
        &document_columns_harness,
        &document_eol_harness,
        &document_convert_eols_harness,
        &document_find_harness,
        &document_boundary_find_harness,
        &document_folded_find_harness,
        &document_indent_harness,
        &document_backspace_harness,
        &document_legacy_find_harness,
        &document_paragraph_harness,
        &document_position_harness,
        &document_word_part_harness,
        &document_word_move_harness,
        &document_word_class_harness,
        &document_last_child_harness,
        &document_fold_highlight_harness,
        &document_trim_harness,
        &fold_marker_harness,
        &fold_stroke_harness,
        &line_markers_harness,
        &annotations_harness,
        &annotation_runs_harness,
        &annotation_width_harness,
        &multiline_annotation_harness,
        &line_levels_harness,
        &geometry_harness,
        &images_harness,
        &indicator_harness,
        &style_harness,
        &autocomplete_harness,
        &call_tip_harness,
        &position_cache_harness,
        &edit_caret_harness,
        &editor_case_edit_harness,
        &editor_line_reverse_harness,
        &editor_line_transpose_harness,
        &editor_lines_join_harness,
        &editor_delete_word_line_harness,
        &editor_word_selection_harness,
        &editor_margin_line_selection_harness,
        &editor_line_selection_harness,
        &editor_lines_split_harness,
        &editor_move_lines_harness,
        &editor_rectangular_paste_harness,
        &eol_badge_harness,
        &subline_lookup_harness,
        &view_caret_harness,
        &wrap_marker_harness,
        &line_wrap_harness,
        &x_positions_harness,
        &representations_harness,
        &unicode_original,
        &case_original,
        &change_history_original,
        &character_original,
        &run_styles_original,
        &undo_original,
        &selection_original,
        &contraction_original,
        &dbcs_original,
        &decoration_original,
        &line_marker_original,
        &per_line_original,
        &geometry_original,
        &images_original,
        &indicator_original,
        &style_original,
        &autocomplete_original,
        &call_tip_original,
        &string_original,
        &document,
        &tests.join("TestDocument.h"),
    ]
    .into_iter()
    .chain(&byte_originals)
    {
        println!("cargo:rerun-if-changed={}", source.display());
    }

    let mut native = cc::Build::new();
    // Compare against the same optimized native contract as the product. Rust
    // Debug still enables its own assertions; /Od changes unspecified C++
    // operand ordering and is not the ABI the Rust controllers implement.
    native
        .cpp(true)
        .opt_level(3)
        .std("c++17")
        .cpp_link_stdlib(None)
        .define("NDEBUG", None)
        .define("BOOST_REGEX_STANDALONE", None)
        .define("SCI_OWNREGEX", None)
        .include(repository)
        .include(repository.join("scintilla/include"))
        .include(output)
        .include(repository.join("scintilla/src"))
        .include(repository.join("scintilla/win32"))
        .include(manifest.join("engine"))
        .include(repository.join("boostregex"))
        .include(lexilla.join("include"))
        .include(output.join("lexilla-port"))
        .include(lexilla.join("lexlib"))
        .include(&tests);
    if native.get_compiler().is_like_msvc() {
        native.flag("/utf-8").flag("/EHsc");
    }

    // Keep this archive and the reference lexers before the production archive
    // so MinGW resolves both sets of Lexilla references in one link pass.
    native
        .clone()
        .files([harness, document, html_harness, python_harness])
        .compile("notex_lexer_reference_harness");
    native
        .clone()
        .include(output)
        .files([
            unicode_harness,
            case_harness,
            brace_overlay_harness,
            cell_delete_lines_harness,
            cell_encoding_harness,
            cell_line_end_harness,
            cell_insert_lines_harness,
            cell_line_end_reset_harness,
            change_history_harness,
            character_harness,
            byte_harness,
            lexilla_support_harness,
            lexilla_word_list_harness,
            lexer_base_harness,
            lexer_access_harness,
            lexer_options_harness,
            character_set_harness,
            shared_lexer_harness,
            regex_policy_harness,
            cell_styles_harness,
            line_index_harness,
            line_vector_harness,
            cell_edit_harness,
            edit_model_harness,
            unique_string_harness,
            key_map_harness,
            key_map_original_harness,
            regex_format_harness,
            view_style_harness,
            margin_view_harness,
            cell_history_harness,
            cell_measure_harness,
            cell_basic_harness,
            cell_control_harness,
            cell_style_apply_harness,
            document_brace_harness,
            document_clock_harness,
            base_policy_harness,
            styled_harness,
            base_extra_batch4_harness,
            line_tabs_batch4_harness,
            lex_interface_batch4_harness,
            document_styling_batch4_harness,
            document_watchers_batch4_harness,
            document_mutation_batch4_harness,
            document_undo_batch4_harness,
            document_annotations_batch4_harness,
            document_configuration_batch4_harness,
            document_markers_batch4_harness,
            split_vector_batch4_harness,
            partitioning_batch4_harness,
            edit_view_state_batch4_harness,
            edit_view_hit_batch4_harness,
            edit_view_measure_batch4_harness,
            edit_view_layout_batch4_harness,
            container_run_styles_batch4_harness,
            line_layout_cache_batch5_harness,
            document_ranges_batch5_harness,
            document_sequence_batch5_harness,
            edit_view_fill_batch5_harness,
            editor_commands_batch5_harness,
            regex_controller_batch5_harness,
            line_layout_batch6_harness,
            document_character_policy_batch6_harness,
            document_indent_control_batch6_harness,
            editor_scroll_batch6_harness,
            editor_navigation_batch6_harness,
            edit_view_decoration_batch6_harness,
            edit_view_background_batch6_harness,
            document_decode_policy_batch7_harness,
            document_defaults_batch7_harness,
            cell_types_batch7_harness,
            windows_policy_batch7_harness,
            base_shell_batch7_harness,
            lex_state_batch7_harness,
            edit_view_selection_paint_batch7_harness,
            edit_view_line_batch7_harness,
            edit_view_guides_batch7_harness,
            editor_caret_batch7_harness,
            editor_selection_core_batch7_harness,
            editor_positioning_batch7_harness,
            base_calltip_batch8_harness,
            windows_scroll_batch8_harness,
            windows_formats_batch8_harness,
            editor_rectangular_batch8_harness,
            edit_view_annotation_batch8_harness,
            edit_view_block_caret_batch8_harness,
            base_completion_start_batch9_harness,
            base_dispatch_batch9_harness,
            windows_drag_batch9_harness,
            windows_drop_data_batch9_harness,
            windows_clipboard_batch9_harness,
            windows_paste_batch9_harness,
            editor_input_batch9_harness,
            editor_indent_batch9_harness,
            edit_view_carets_batch9_harness,
            edit_view_eol_annotation_batch9_harness,
            edit_view_fold_lines_batch9_harness,
            edit_view_indicator_rect_batch9_harness,
            representation_storage_batch10_harness,
            windows_text_batch10_harness,
            editor_character_batch10_harness,
            edit_view_indicators_batch10_harness,
            edit_view_paint_batch10_harness,
            editor_sort_batch10_harness,
            break_finder_batch11_harness,
            break_construct_batch11_harness,
            windows_input_tables_batch11_harness,
            windows_ime_basic_batch11_harness,
            windows_ime_inline_batch11_harness,
            editor_pointer_batch11_harness,
            editor_mouse_batch11_harness,
            edit_view_print_batch11_harness,
            edit_view_eol_batch11_harness,
            windows_ime_reconvert_batch12_harness,
            windows_im_context_batch12_harness,
            windows_runtime_batch12_harness,
            document_transform_batch12_harness,
            document_helpers_batch12_harness,
            document_eol_controller_batch12_harness,
            document_guards_batch12_harness,
            document_column_controller_batch12_harness,
            editor_mouse_move_batch12_harness,
            editor_legacy_full_batch12_harness,
            editor_helpers_batch12_harness,
            editor_dispatch_batch12_harness,
            edit_view_foreground_batch12_harness,
            view_defaults_batch12_harness,
            run_threads_batch13_harness,
            document_find_policy_batch13_harness,
            windows_caret_batch13_harness,
            windows_cursor_batch13_harness,
            windows_bounds_batch13_harness,
            windows_codec_batch13_harness,
            windows_fold_batch13_harness,
            windows_com_batch13_harness,
            editor_viewport_batch13_harness,
            editor_policy_header_batch13_harness,
            selection_text_batch13_harness,
            editor_transfer_batch13_harness,
            windows_wheel_batch14_harness,
            windows_message_lifecycle_batch14_harness,
            windows_message_edit_batch14_harness,
            windows_message_key_batch14_harness,
            windows_message_mouse_batch14_harness,
            windows_render_basic_batch14_harness,
            windows_render_creation_batch14_harness,
            editor_clipboard_batch14_harness,
            editor_wrapping_batch14_harness,
            editor_paint_batch14_harness,
            editor_search_batch14_harness,
            windows_message_sci_batch15_harness,
            windows_wnd_proc_batch15_harness,
            windows_thunks_batch15_harness,
            windows_paint_batch15_harness,
            editor_style_messages_batch15_harness,
            editor_styling_batch15_harness,
            editor_replace_batch15_harness,
            editor_history_batch15_harness,
            editor_selection_messages_batch15_harness,
            windows_shell_batch16_harness,
            windows_leaf_batch16_harness,
            windows_hanja_batch16_harness,
            windows_render_lifecycle_batch16_harness,
            windows_render_params_batch16_harness,
            editor_text_io_batch16_harness,
            editor_folding_batch16_harness,
            editor_surface_geometry_batch16_harness,
            editor_visibility_batch16_harness,
            editor_caret_view_batch16_harness,
            editor_document_swap_batch16_harness,
            editor_results_batch16_harness,
            editor_defaults_batch17_harness,
            editor_hover_batch17_harness,
            editor_notifications_batch17_harness,
            editor_modified_batch17_harness,
            selection_header_batch17_harness,
            editor_remaining_state_batch17_harness,
            indicator_header_batch17_harness,
            windows_surface_header_batch17_harness,
            windows_gdi_state_batch17_harness,
            sparse_vector_batch18_harness,
            elapsed_period_batch18_harness,
            core_character_headers_batch18_harness,
            listbox_items_batch18_harness,
            listbox_geometry_batch18_harness,
            listbox_measure_batch18_harness,
            listbox_draw_batch18_harness,
            listbox_window_batch18_harness,
            windows_gdi_text_batch18_harness,
            windows_platform_dpi_batch18_harness,
            small_state_headers_batch19_harness,
            call_tip_control_batch19_harness,
            style_font_defaults_batch19_harness,
            scaled_vector_control_batch19_harness,
            adapter_selectors_batch19_harness,
            change_stack_control_batch19_harness,
            annotations_controller_batch19_harness,
            autocomplete_controller_batch19_harness,
            listbox_lifecycle_batch19_harness,
            windows_gdi_draw_batch19_harness,
            windows_d2d_state_batch19_harness,
            windows_d2d_draw_batch19_harness,
            windows_platform_resources_batch19_harness,
            windows_platform_geometry_batch19_harness,
            gdi_original_batch19,
            d2d_original_batch19,
            change_log_control_batch20_harness,
            change_log_sequence_batch20_harness,
            images_controller_batch20_harness,
            unicode_trim_control_batch20_harness,
            storage_adapter_control_batch20_harness,
            line_storage_control_batch20_harness,
            undo_append_control_batch20_harness,
            windows_d2d_bitmap_batch20_harness,
            windows_d2d_text_batch20_harness,
            windows_d2d_clusters_batch20_harness,
            windows_d2d_font_batch20_harness,
            windows_d2d_blob_batch20_harness,
            windows_d2d_layout_batch20_harness,
            geometry_header_batch20_harness,
            windows_platform_cursor_batch20_harness,
            windows_cursor_policy_batch20_harness,
            editor_ensure_visible_batch20_harness,
            lexer_adapter_policy_batch20_harness,
            cpp_adapter_policy_batch20_harness,
            loader_cache_batch20_harness,
            document_boundary_control_batch21_harness,
            run_adapter_control_batch21_harness,
            per_line_markers_batch21_harness,
            per_line_int_control_batch21_harness,
            per_line_annotation_control_batch21_harness,
            windows_d2d_global_batch21_harness,
            windows_d2d_loader_batch21_harness,
            undo_remaining_batch21_harness,
            marker_drawing_batch21_harness,
            engine_defaults_batch21_harness,
            engine_pointer_batch21_harness,
            engine_selectors_batch21_harness,
            lexer_inline_batch21_harness,
            lexer_base_controller_batch21_harness,
            view_constructor_batch21_harness,
            position_residual_batch21_harness,
            document_small_batch21_harness,
            selection_defaults_batch21_harness,
            lexer_keyword_extra_batch21_harness,
            undo_original_batch21,
            wrap_adapter_batch22_harness,
            lexer_span_batch22_harness,
            lexer_tail_batch22_harness,
            lexer_front_batch22_harness,
            lexer_front_helpers_batch22_harness,
            lexer_derived_properties_batch22_harness,
            lexer_getter_batch22_harness,
            lexer_metadata_extras_batch22_harness,
            lexer_support_remaining_batch22_harness,
            lexer_substyles_control_batch22_harness,
            lexer_front_defaults_batch22_harness,
            category_original_batch22,
            lexer_sparse_control_batch23_harness,
            lexer_constructor_extras_batch23_harness,
            lexer_initial_style_batch23_harness,
            document_count_stream_batch23_harness,
            editor_dispatch_math_batch23_harness,
            cell_position_residual_batch23_harness,
            document_last_child_control_batch23_harness,
            run_styles_harness,
            scaled_vector_harness,
            selection_harness,
            undo_policy_harness,
            contraction_harness,
            dbcs_harness,
            decoration_harness,
            document_segments_harness,
            document_decode_harness,
            document_character_before_harness,
            document_count_harness,
            document_columns_harness,
            document_eol_harness,
            document_convert_eols_harness,
            document_find_harness,
            document_boundary_find_harness,
            document_folded_find_harness,
            document_indent_harness,
            document_backspace_harness,
            document_legacy_find_harness,
            document_paragraph_harness,
            document_position_harness,
            document_word_part_harness,
            document_word_move_harness,
            document_word_class_harness,
            document_last_child_harness,
            document_fold_highlight_harness,
            document_trim_harness,
            fold_marker_harness,
            fold_stroke_harness,
            line_markers_harness,
            annotations_harness,
            annotation_runs_harness,
            annotation_width_harness,
            multiline_annotation_harness,
            line_levels_harness,
            geometry_harness,
            images_harness,
            indicator_harness,
            style_harness,
            autocomplete_harness,
            call_tip_harness,
            position_cache_harness,
            edit_caret_harness,
            editor_case_edit_harness,
            editor_line_reverse_harness,
            editor_line_transpose_harness,
            editor_lines_join_harness,
            editor_delete_word_line_harness,
            editor_word_selection_harness,
            editor_margin_line_selection_harness,
            editor_line_selection_harness,
            editor_lines_split_harness,
            editor_move_lines_harness,
            editor_rectangular_paste_harness,
            eol_badge_harness,
            subline_lookup_harness,
            view_caret_harness,
            wrap_marker_harness,
            line_wrap_harness,
            x_positions_harness,
            representations_harness,
        ])
        .compile("notex_unicode_reference_harness");
    // Entry points over the original document-layer classes for the Rust src/sci port.
    // Compiled before the original archive so MinGW resolves its references in one pass.
    let sci_document_harness = manifest.join("tests/native_sci_document_reference.cxx");
    println!("cargo:rerun-if-changed={}", sci_document_harness.display());
    native.clone().file(sci_document_harness).compile("notex_sci_document_reference");
    native
        .clone()
        .define("Scintilla", "NotexReferenceScintilla")
        .files([
            unicode_original,
            case_original,
            change_history_original,
            character_original,
            run_styles_original,
            undo_original,
            selection_original,
            contraction_original,
            dbcs_original,
            decoration_original,
            line_marker_original,
            per_line_original,
            geometry_original,
            images_original,
            indicator_original,
            style_original,
            autocomplete_original,
            call_tip_original,
            string_original,
        ])
        .files(byte_originals)
        .compile("notex_unicode_reference_original");
    native.clone().define("Lexilla", "NotexReferenceLexilla")
        .files(["PropSetSimple.cxx", "CharacterSet.cxx", "InList.cxx", "CharacterCategory.cxx", "WordList.cxx",
            "Accessor.cxx", "LexAccessor.cxx", "StyleContext.cxx", "LexerBase.cxx", "DefaultLexer.cxx", "LexerModule.cxx", "LexerSimple.cxx"]
            .map(|name| lexilla.join("lexlib").join(name)))
        .compile("notex_lexilla_support_original");
    let mut catalogue_original = native.clone();
    for name in ["GetLexerCount", "GetLexerName", "GetLexerFactory", "CreateLexer", "LexerNameFromID",
        "GetLibraryPropertyNames", "SetLibraryProperty", "GetNameSpace", "AddStaticLexerModule"] {
        catalogue_original.define(name, format!("NotexReference{name}").as_str());
    }
    // Modules implemented in Rust have no native product symbol; the original
    // catalogue refers to the original modules the reference build renamed.
    let rust_modules = fs::read_to_string(manifest.join("engine/rust_lexer_modules.txt"))
        .expect("read Rust lexer module list");
    for symbol in rust_modules.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')) {
        let symbol = symbol.split_whitespace().next().unwrap();
        catalogue_original.define(symbol, format!("{symbol}Original").as_str());
    }
    catalogue_original.define("LEXILLA_NO_EXPORT", None).file(lexilla.join("src/Lexilla.cxx"))
        .compile("notex_lexer_catalogue_original");
    for (source, symbol, renamed, archive) in [
        ("LexAsn1.cxx", "lmAsn1", "lmAsn1Original", "asn1"),
        ("LexBatch.cxx", "lmBatch", "lmBatchOriginal", "batch"),
        ("LexCmake.cxx", "lmCmake", "lmCmakeOriginal", "cmake"),
        ("LexConf.cxx", "lmConf", "lmConfOriginal", "conf"),
        ("LexDiff.cxx", "lmDiff", "lmDiffOriginal", "diff"),
        ("LexForth.cxx", "lmForth", "lmForthOriginal", "forth"),
        ("LexInno.cxx", "lmInno", "lmInnoOriginal", "inno"),
        ("LexIndent.cxx", "lmIndent", "lmIndentOriginal", "indent"),
        ("LexJSON.cxx", "lmJSON", "lmJSONOriginal", "json"),
        ("LexKix.cxx", "lmKix", "lmKixOriginal", "kix"),
        ("LexMake.cxx", "lmMake", "lmMakeOriginal", "make"),
        ("LexMaxima.cxx", "lmMaxima", "lmMaximaOriginal", "maxima"),
        ("LexNull.cxx", "lmNull", "lmNullOriginal", "null"),
        ("LexPO.cxx", "lmPO", "lmPOOriginal", "po"),
        (
            "LexPowerShell.cxx",
            "lmPowerShell",
            "lmPowerShellOriginal",
            "powershell",
        ),
        ("LexProps.cxx", "lmProps", "lmPropsOriginal", "props"),
        ("LexR.cxx", "lmR", "lmROriginal", "r"),
        ("LexRust.cxx", "lmRust", "lmRustOriginal", "rust"),
        (
            "LexRegistry.cxx",
            "lmRegistry",
            "lmRegistryOriginal",
            "registry",
        ),
        (
            "LexSmalltalk.cxx",
            "lmSmalltalk",
            "lmSmalltalkOriginal",
            "smalltalk",
        ),
        ("LexSorcus.cxx", "lmSorc", "lmSorcOriginal", "sorcus"),
        ("LexSpice.cxx", "lmSpice", "lmSpiceOriginal", "spice"),
        ("LexMPT.cxx", "lmLot", "lmLotOriginal", "lot"),
        ("LexMMIXAL.cxx", "lmMMIXAL", "lmMMIXALOriginal", "mmixal"),
        ("LexCsound.cxx", "lmCsound", "lmCsoundOriginal", "csound"),
        (
            "LexEScript.cxx",
            "lmESCRIPT",
            "lmESCRIPTOriginal",
            "escript",
        ),
        (
            "LexCrontab.cxx",
            "lmNncrontab",
            "lmNncrontabOriginal",
            "crontab",
        ),
        ("LexPLM.cxx", "lmPLM", "lmPLMOriginal", "plm"),
        ("LexLout.cxx", "lmLout", "lmLoutOriginal", "lout"),
        ("LexLisp.cxx", "lmLISP", "lmLISPOriginal", "lisp"),
        ("LexEiffel.cxx", "lmEiffel", "lmEiffelOriginal", "eiffel"),
        ("LexBibTeX.cxx", "lmBibTeX", "lmBibTeXOriginal", "bibtex"),
        (
            "LexBullant.cxx",
            "lmBullant",
            "lmBullantOriginal",
            "bullant",
        ),
        ("LexStata.cxx", "lmStata", "lmStataOriginal", "stata"),
        ("LexAVE.cxx", "lmAVE", "lmAVEOriginal", "ave"),
        ("LexGAP.cxx", "lmGAP", "lmGAPOriginal", "gap"),
        ("LexASY.cxx", "lmASY", "lmASYOriginal", "asy"),
        ("LexAPDL.cxx", "lmAPDL", "lmAPDLOriginal", "apdl"),
        ("LexSAS.cxx", "lmSAS", "lmSASOriginal", "sas"),
        ("LexAVS.cxx", "lmAVS", "lmAVSOriginal", "avs"),
        ("LexDMIS.cxx", "lmDMIS", "lmDMISOriginal", "dmis"),
        ("LexDMAP.cxx", "lmDMAP", "lmDMAPOriginal", "dmap"),
        ("LexPOV.cxx", "lmPOV", "lmPOVOriginal", "pov"),
        ("LexOpal.cxx", "lmOpal", "lmOpalOriginal", "opal"),
        ("LexSML.cxx", "lmSML", "lmSMLOriginal", "sml"),
        ("LexCaml.cxx", "lmCaml", "lmCamlOriginal", "caml"),
        (
            "LexEDIFACT.cxx",
            "lmEDIFACT",
            "lmEDIFACTOriginal",
            "edifact",
        ),
        ("LexSINEX.cxx", "lmSINEX", "lmSINEXOriginal", "sinex"),
        ("LexTAL.cxx", "lmTAL", "lmTALOriginal", "tal"),
        ("LexTACL.cxx", "lmTACL", "lmTACLOriginal", "tacl"),
        ("LexSTTXT.cxx", "lmSTTXT", "lmSTTXTOriginal", "sttxt"),
        ("LexVB.cxx", "lmVB", "lmVBOriginal", "vb"),
        ("LexCIL.cxx", "lmCIL", "lmCILOriginal", "cil"),
        (
            "LexFlagship.cxx",
            "lmFlagShip",
            "lmFlagShipOriginal",
            "flagship",
        ),
        ("LexX12.cxx", "lmX12", "lmX12Original", "x12"),
        ("LexTCL.cxx", "lmTCL", "lmTCLOriginal", "tcl"),
        ("LexA68k.cxx", "lmA68k", "lmA68kOriginal", "a68k"),
        ("LexPS.cxx", "lmPS", "lmPSOriginal", "ps"),
        (
            "LexScriptol.cxx",
            "lmScriptol",
            "lmScriptolOriginal",
            "scriptol",
        ),
        ("LexAda.cxx", "lmAda", "lmAdaOriginal", "ada"),
        ("LexMSSQL.cxx", "lmMSSQL", "lmMSSQLOriginal", "mssql"),
        ("LexRebol.cxx", "lmREBOL", "lmREBOLOriginal", "rebol"),
        (
            "LexMetapost.cxx",
            "lmMETAPOST",
            "lmMETAPOSTOriginal",
            "metapost",
        ),
        (
            "LexSearchResult.cxx",
            "lmSearchResult",
            "lmSearchResultOriginal",
            "search_result",
        ),
        (
            "LexSpecman.cxx",
            "lmSpecman",
            "lmSpecmanOriginal",
            "specman",
        ),
        (
            "LexGui4Cli.cxx",
            "lmGui4Cli",
            "lmGui4CliOriginal",
            "gui4cli",
        ),
        ("LexTOML.cxx", "lmTOML", "lmTOMLOriginal", "toml"),
        ("LexYAML.cxx", "lmYAML", "lmYAMLOriginal", "yaml"),
        ("LexCPP.cxx", "lmCPP", "lmCPPOriginal", "cpp"),
        ("LexHTML.cxx", "lmHTML", "lmHTMLOriginal", "html"),
        ("LexPython.cxx", "lmPython", "lmPythonOriginal", "python"),
    ] {
        let mut reference = native.clone();
        reference.define(symbol, renamed);
        if source == "LexEiffel.cxx" {
            reference.define("lmEiffelkw", "lmEiffelkwOriginal");
        } else if source == "LexVB.cxx" {
            reference.define("lmVBScript", "lmVBScriptOriginal");
        } else if source == "LexCPP.cxx" {
            reference.define("LexerCPP", "LexerCPPOriginal");
            reference.define("lmCPPNoCase", "lmCPPNoCaseOriginal");
        } else if source == "LexHTML.cxx" {
            reference.define("LexerHTML", "LexerHTMLOriginal");
            reference.define("lmXML", "lmXMLOriginal");
            reference.define("lmPHPSCRIPT", "lmPHPSCRIPTOriginal");
        }
        reference
            .file(lexilla.join("lexers").join(source))
            .compile(&format!("notex_lexer_reference_{archive}"));
    }
    super::ported_lexers::build_references(repository, &native);
}

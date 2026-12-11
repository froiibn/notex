use std::{
    collections::BTreeMap,
    env,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

use quick_xml::{
    Reader, XmlVersion,
    escape::unescape,
    events::{BytesStart, Event},
};

mod cpp_lexer;
mod html_lexer;
#[path = "../src/editor/keyword_classes.rs"]
mod keyword_classes;
mod lexer_reference_tests;
mod lexer_catalogue;
mod lexer_access_sources;
mod lexer_options_sources;
mod lexer_character_set_sources;
mod lexer_shared_sources;
mod encoding_model_sources;
mod regex_policy_sources;
mod localization;
mod ported_lexers;
mod python_lexer;
mod scintilla_annotation_runs_sources;
mod scintilla_annotation_sources;
mod scintilla_annotation_width_sources;
mod scintilla_brace_overlay_sources;
mod scintilla_cell_delete_lines_sources;
mod scintilla_cell_encoding_sources;
mod scintilla_cell_styles_sources;
mod scintilla_line_index_sources;
mod scintilla_line_vector_sources;
mod scintilla_cell_edit_sources;
mod scintilla_edit_model_sources;
mod scintilla_key_map_sources;
mod scintilla_view_style_sources;
mod scintilla_margin_view_sources;
mod scintilla_cell_history_sources;
mod scintilla_cell_measure_sources;
mod scintilla_cell_basic_sources;
mod scintilla_cell_control_sources;
mod scintilla_cell_style_apply_sources;
mod scintilla_document_brace_sources;
mod scintilla_document_clock_sources;
mod scintilla_unused_regex_sources;
mod scintilla_base_sources;
mod scintilla_base_extra_sources;
mod scintilla_cell_position_residual_sources;
mod scintilla_document_last_child_control_sources;
mod lexer_sparse_control_sources;
mod lexer_constructor_extras_sources;
mod lexer_initial_style_sources;
mod scintilla_document_count_stream_sources;
mod scintilla_editor_dispatch_math_sources;
mod scintilla_wrap_adapter_control_sources;
mod scintilla_dead_helpers_sources;
mod lexer_span_policy_sources;
mod lexer_tail_controllers_sources;
mod lexer_front_controllers_sources;
mod lexer_front_helpers_sources;
mod lexer_derived_properties_sources;
mod lexer_getter_residual_sources;
mod lexer_metadata_extras_sources;
mod lexer_support_remaining_sources;
mod lexer_substyles_control_sources;
mod lexer_front_defaults_sources;
mod scintilla_document_boundary_control_sources;
mod scintilla_run_adapter_control_sources;
mod scintilla_per_line_markers_sources;
mod scintilla_per_line_int_control_sources;
mod scintilla_per_line_annotation_control_sources;
mod scintilla_windows_d2d_global_sources;
mod scintilla_undo_remaining_sources;
mod scintilla_marker_drawing_sources;
mod scintilla_engine_defaults_sources;
mod scintilla_view_constructor_sources;
mod scintilla_position_residual_sources;
mod scintilla_document_small_sources;
mod scintilla_selection_defaults_sources;
mod lexer_inline_header_sources;
mod lexer_access_controller_sources;
mod lexer_base_controller_sources;
mod wordlist_controller_sources;
mod lexer_keyword_extra_sources;
mod scintilla_loader_cache_control_sources;
mod scintilla_change_log_control_sources;
mod scintilla_images_controller_sources;
mod scintilla_unicode_trim_control_sources;
mod scintilla_storage_adapter_control_sources;
mod scintilla_line_storage_control_sources;
mod scintilla_undo_append_control_sources;
mod scintilla_windows_d2d_bitmap_sources;
mod scintilla_windows_d2d_text_sources;
mod scintilla_windows_d2d_font_sources;
mod scintilla_windows_d2d_blob_sources;
mod scintilla_windows_d2d_layout_sources;
mod scintilla_geometry_header_sources;
mod scintilla_windows_platform_cursor_sources;
mod scintilla_editor_ensure_visible_sources;
mod native_lexer_policy_sources;
mod scintilla_small_state_header_sources;
mod scintilla_call_tip_control_sources;
mod scintilla_scaled_vector_control_sources;
mod scintilla_adapter_selector_sources;
mod scintilla_change_stack_control_sources;
mod scintilla_annotations_controller_sources;
mod scintilla_autocomplete_controller_sources;
mod scintilla_listbox_lifecycle_sources;
mod scintilla_windows_gdi_draw_sources;
mod scintilla_windows_d2d_state_sources;
mod scintilla_windows_d2d_draw_sources;
mod scintilla_windows_platform_resources_sources;
mod scintilla_windows_platform_geometry_sources;
mod scintilla_windows_d2d_reference_sources;
mod scintilla_sparse_vector_sources;
mod scintilla_elapsed_period_sources;
mod scintilla_core_character_header_sources;
mod scintilla_listbox_items_sources;
mod scintilla_listbox_geometry_sources;
mod scintilla_listbox_measure_sources;
mod scintilla_listbox_draw_sources;
mod scintilla_listbox_window_sources;
mod scintilla_windows_gdi_text_sources;
mod scintilla_windows_platform_dpi_sources;
mod scintilla_editor_defaults_sources;
mod scintilla_editor_hover_sources;
mod scintilla_editor_notifications_sources;
mod scintilla_editor_modified_sources;
mod scintilla_selection_header_sources;
mod scintilla_editor_remaining_state_sources;
mod scintilla_indicator_header_sources;
mod scintilla_windows_surface_header_sources;
mod scintilla_windows_gdi_state_sources;
mod scintilla_windows_shell_sources;
mod scintilla_windows_leaf_sources;
mod scintilla_windows_hanja_sources;
mod scintilla_windows_render_lifecycle_sources;
mod scintilla_windows_render_params_sources;
mod scintilla_editor_text_io_sources;
mod scintilla_editor_folding_sources;
mod scintilla_editor_surface_geometry_sources;
mod scintilla_editor_visibility_sources;
mod scintilla_editor_caret_view_sources;
mod scintilla_editor_document_swap_sources;
mod scintilla_editor_results_sources;
mod scintilla_windows_message_sci_sources;
mod scintilla_windows_wnd_proc_sources;
mod scintilla_windows_thunks_sources;
mod scintilla_windows_paint_sources;
mod scintilla_editor_style_messages_sources;
mod scintilla_editor_styling_sources;
mod scintilla_editor_replace_sources;
mod scintilla_editor_history_sources;
mod scintilla_editor_selection_messages_sources;
mod scintilla_windows_wheel_sources;
mod scintilla_windows_message_lifecycle_sources;
mod scintilla_windows_message_edit_sources;
mod scintilla_windows_message_key_sources;
mod scintilla_windows_message_mouse_sources;
mod scintilla_windows_render_basic_sources;
mod scintilla_windows_render_creation_sources;
mod scintilla_editor_clipboard_sources;
mod scintilla_editor_wrapping_sources;
mod scintilla_editor_paint_sources;
mod scintilla_editor_search_sources;
mod scintilla_run_threads_sources;
mod scintilla_document_find_policy_sources;
mod scintilla_windows_caret_sources;
mod scintilla_windows_cursor_sources;
mod scintilla_windows_bounds_sources;
mod scintilla_windows_codec_sources;
mod scintilla_windows_fold_sources;
mod scintilla_windows_com_sources;
mod scintilla_editor_viewport_sources;
mod scintilla_editor_policy_header_sources;
mod scintilla_selection_text_sources;
mod scintilla_editor_transfer_sources;
mod scintilla_windows_ime_reconvert_sources;
mod scintilla_windows_im_context_sources;
mod scintilla_windows_runtime_sources;
mod scintilla_document_transform_sources;
mod scintilla_document_helpers_sources;
mod scintilla_document_eol_controller_sources;
mod scintilla_document_guards_sources;
mod scintilla_document_column_controller_sources;
mod scintilla_editor_mouse_move_sources;
mod scintilla_editor_legacy_full_sources;
mod scintilla_editor_helpers_sources;
mod scintilla_editor_dispatch_sources;
mod scintilla_edit_view_foreground_sources;
mod scintilla_view_defaults_sources;
mod scintilla_editor_dispatch_oracle;
mod scintilla_break_finder_sources;
mod scintilla_break_construct_sources;
mod scintilla_windows_input_tables_sources;
mod scintilla_windows_ime_basic_sources;
mod scintilla_windows_ime_inline_sources;
mod scintilla_editor_pointer_sources;
mod scintilla_editor_mouse_sources;
mod scintilla_edit_view_print_sources;
mod scintilla_edit_view_eol_sources;
mod scintilla_representation_storage_sources;
mod scintilla_windows_text_sources;
mod scintilla_editor_character_sources;
mod scintilla_edit_view_indicators_sources;
mod scintilla_edit_view_paint_sources;
mod scintilla_base_completion_start_sources;
mod scintilla_base_dispatch_sources;
mod scintilla_windows_drag_sources;
mod scintilla_windows_drop_data_sources;
mod scintilla_windows_clipboard_sources;
mod scintilla_windows_paste_sources;
mod scintilla_editor_input_sources;
mod scintilla_editor_indent_sources;
mod scintilla_edit_view_carets_sources;
mod scintilla_edit_view_eol_annotation_sources;
mod scintilla_edit_view_fold_lines_sources;
mod scintilla_edit_view_indicator_rect_sources;
mod scintilla_base_calltip_sources;
mod scintilla_windows_scroll_sources;
mod scintilla_windows_formats_sources;
mod scintilla_editor_rectangular_sources;
mod scintilla_edit_view_annotation_sources;
mod scintilla_edit_view_block_caret_sources;
mod scintilla_document_decode_policy_sources;
mod scintilla_document_defaults_sources;
mod scintilla_cell_types_sources;
mod scintilla_windows_policy_sources;
mod scintilla_base_shell_sources;
mod scintilla_lex_state_sources;
mod scintilla_edit_view_selection_paint_sources;
mod scintilla_edit_view_line_sources;
mod scintilla_edit_view_guides_sources;
mod scintilla_editor_caret_sources;
mod scintilla_editor_selection_core_sources;
mod scintilla_editor_positioning_sources;
mod scintilla_line_layout_sources;
mod scintilla_document_character_policy_sources;
mod scintilla_document_indent_control_sources;
mod scintilla_editor_scroll_sources;
mod scintilla_editor_navigation_sources;
mod scintilla_edit_view_decoration_sources;
mod scintilla_edit_view_background_sources;
mod scintilla_line_layout_cache_sources;
mod scintilla_document_header_sources;
mod scintilla_document_sequence_sources;
mod scintilla_edit_view_fill_sources;
mod scintilla_editor_commands_sources;
mod rust_regex_reference_sources;
mod scintilla_line_tabs_sources;
mod scintilla_lex_interface_sources;
mod scintilla_document_styling_sources;
mod scintilla_document_watchers_sources;
mod scintilla_document_mutation_sources;
mod scintilla_document_undo_sources;
mod scintilla_document_annotations_sources;
mod scintilla_document_configuration_sources;
mod scintilla_document_markers_sources;
mod scintilla_split_vector_sources;
mod scintilla_partitioning_sources;
mod scintilla_edit_view_state_sources;
mod scintilla_edit_view_hit_sources;
mod scintilla_edit_view_measure_sources;
mod scintilla_edit_view_layout_sources;
mod scintilla_edit_view_styled_sources;
mod scintilla_cell_insert_lines_sources;
mod scintilla_cell_line_end_reset_sources;
mod scintilla_cell_line_end_sources;
mod scintilla_document_backspace_sources;
mod scintilla_document_boundary_find_sources;
mod scintilla_document_character_before_sources;
mod scintilla_document_columns_sources;
mod scintilla_document_convert_eols_sources;
mod scintilla_document_count_sources;
mod scintilla_document_decode_sources;
mod scintilla_document_eol_sources;
mod scintilla_document_find_sources;
mod scintilla_document_fold_highlight_sources;
mod scintilla_document_folded_find_sources;
mod scintilla_document_indent_sources;
mod scintilla_document_last_child_sources;
mod scintilla_document_legacy_find_sources;
mod scintilla_document_paragraph_sources;
mod scintilla_document_position_sources;
mod scintilla_document_segment_sources;
mod scintilla_document_trim_sources;
mod scintilla_document_word_class_sources;
mod scintilla_document_word_move_sources;
mod scintilla_document_word_part_sources;
mod scintilla_edit_caret_sources;
mod scintilla_editor_case_edit_sources;
mod scintilla_editor_delete_word_line_sources;
mod scintilla_editor_line_reverse_sources;
mod scintilla_editor_line_selection_sources;
mod scintilla_editor_line_transpose_sources;
mod scintilla_editor_lines_join_sources;
mod scintilla_editor_lines_split_sources;
mod scintilla_editor_margin_line_selection_sources;
mod scintilla_editor_move_lines_sources;
mod scintilla_editor_rectangular_paste_sources;
mod scintilla_editor_word_selection_sources;
mod scintilla_eol_badge_sources;
mod scintilla_fold_stroke_sources;
mod scintilla_keymap;
mod scintilla_line_level_sources;
mod scintilla_line_marker_sources;
mod scintilla_line_wrap_sources;
mod scintilla_multiline_annotation_sources;
mod scintilla_per_line_sources;
mod scintilla_position_cache_sources;
mod scintilla_representation_sources;
mod scintilla_selection_sources;
mod scintilla_subline_lookup_sources;
mod scintilla_undo_sources;
mod scintilla_view_caret_sources;
mod scintilla_wrap_marker_sources;
mod scintilla_x_positions_sources;
mod unicode_search_table;
mod word_boundary_table;

use keyword_classes::{HYPERTEXT_KEYWORDS, keyword_index};

fn port_dir() -> PathBuf {
    PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Cargo manifest directory"))
}

fn upstream_dir() -> PathBuf {
    static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| crate::upstream::root(&port_dir())).clone()
}

pub fn build() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest = env::var_os("CARGO_MANIFEST_DIR").expect("Cargo manifest directory");
    let upstream = upstream_dir();
    let repository = upstream.as_path();
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    scintilla_geometry_header_sources::generate(repository, &output);
    scintilla_undo_remaining_sources::header(repository,&output);
    scintilla_split_vector_sources::generate(repository, &output);
    scintilla_partitioning_sources::generate(repository, &output);
    scintilla_position_residual_sources::partition_header(&output);
    scintilla_sparse_vector_sources::generate(repository, &output);
    scintilla_elapsed_period_sources::generate(repository, &output);
    scintilla_core_character_header_sources::generate(repository, &output);
    scintilla_small_state_header_sources::generate(repository, &output);
    let call_tip_adapter=scintilla_call_tip_control_sources::prepare(repository, Path::new(&manifest), &output);
    let style_adapter=scintilla_call_tip_control_sources::style_adapter(Path::new(&manifest), &output);
    let scaled_vector_adapter=scintilla_scaled_vector_control_sources::prepare(repository, Path::new(&manifest), &output);
    let adapter_selectors=scintilla_adapter_selector_sources::prepare(repository, Path::new(&manifest), &output);
    let change_history_adapter=scintilla_change_stack_control_sources::prepare(repository, Path::new(&manifest), &output);
    scintilla_change_log_control_sources::postprocess(&change_history_adapter,Path::new(&manifest),&output);
    let annotations_adapter=scintilla_annotations_controller_sources::generate(Path::new(&manifest), &output);
    let autocomplete_adapter=scintilla_autocomplete_controller_sources::generate(repository, Path::new(&manifest), &output);
    let images_adapter=scintilla_images_controller_sources::generate(Path::new(&manifest), &output);
    let unicode_trim_adapters=scintilla_unicode_trim_control_sources::prepare(repository,Path::new(&manifest),&output);
    let storage_adapters=scintilla_storage_adapter_control_sources::prepare(Path::new(&manifest),&output);
    let line_storage_adapters=scintilla_line_storage_control_sources::prepare(Path::new(&manifest),&output);
    let undo_policy_adapter=scintilla_undo_append_control_sources::prepare(Path::new(&manifest),&output);
    let loader_cache_adapters=scintilla_loader_cache_control_sources::prepare(Path::new(&manifest),&output);
    let run_styles_adapter=scintilla_run_adapter_control_sources::prepare(Path::new(&manifest),&output);
    let wrap_adapter=scintilla_wrap_adapter_control_sources::prepare(Path::new(&manifest),&output);
    let character_adapter = scintilla_core_character_header_sources::category_adapter(Path::new(&manifest), &output);
    scintilla_selection_header_sources::generate(repository, &output);
    scintilla_indicator_header_sources::header(repository, &output);
    scintilla_windows_wheel_sources::generate(repository, &output);
    scintilla_windows_surface_header_sources::header(&output);
    scintilla_run_threads_sources::header(repository, Path::new(&manifest), &output);
    scintilla_editor_policy_header_sources::header(repository, Path::new(&manifest), &output);
    scintilla_selection_text_sources::header(repository, Path::new(&manifest), &output);
    scintilla_editor_styling_sources::header(&output);
    scintilla_editor_defaults_sources::header(&output);
    let indicator_adapter = scintilla_indicator_header_sources::adapter(repository, Path::new(&manifest), &output);
    scintilla_view_defaults_sources::header(repository, &output);
    scintilla_cell_types_sources::generate_header(repository, &output);
    scintilla_margin_view_sources::header(repository, &output);
    scintilla_edit_view_styled_sources::header(&output);
    scintilla_document_header_sources::generate(repository, &output);
    scintilla_document_small_sources::header(&output);
    println!("cargo:rerun-if-changed={}", Path::new(&manifest).join("engine/scintilla_document_columns.cxx").display());
    let document_columns = scintilla_document_column_controller_sources::prepare(Path::new(&manifest), &output);
    let document_decode = scintilla_document_decode_policy_sources::prepare(repository, Path::new(&manifest), &output);
    println!("cargo:rerun-if-changed={}", repository.join("scintilla/win32/ScintillaWin.cxx").display());
    let windows_hanja = scintilla_windows_hanja_sources::prepare(repository, &output);
    let scintilla_windows = scintilla_windows_policy_sources::prepare(repository, &output);
    scintilla_windows_scroll_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_formats_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_drag_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_drop_data_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_clipboard_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_paste_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_text_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_input_tables_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_ime_basic_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_ime_inline_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_ime_reconvert_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_im_context_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_runtime_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_caret_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_cursor_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_bounds_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_codec_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_fold_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_com_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_message_lifecycle_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_message_edit_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_message_key_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_message_mouse_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_render_basic_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_render_creation_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_message_sci_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_wnd_proc_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_thunks_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_paint_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_shell_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_leaf_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_render_lifecycle_sources::postprocess(&scintilla_windows, &output);
    scintilla_windows_render_params_sources::postprocess(&scintilla_windows, &output);
    let cell_buffer = scintilla_cell_encoding_sources::prepare(repository, &output);
    let position_layout = scintilla_position_cache_sources::prepare(repository, &output);
    let mut position_policy=fs::read_to_string(&position_layout).unwrap();
    scintilla_position_residual_sources::replace(&mut position_policy,Path::new(&manifest),&output);
    fs::write(&position_layout,position_policy).unwrap();
    let document = scintilla_document_segment_sources::prepare(repository, &output);
    let mut document_boundary=fs::read_to_string(&document).unwrap();
    scintilla_document_boundary_control_sources::replace(&mut document_boundary,Path::new(&manifest),&output);
    fs::write(&document,document_boundary).unwrap();
    scintilla_document_small_sources::postprocess(&document,&output);
    let edit_view = scintilla_edit_caret_sources::prepare(repository, &output);
    let editor = scintilla_editor_move_lines_sources::prepare(repository, &output);
    scintilla_editor_ensure_visible_sources::postprocess(&editor,Path::new(&manifest),&output);
    let line_marker = scintilla_line_marker_sources::prepare(repository, &output);
    let per_line = scintilla_per_line_sources::prepare(repository, &output);
    let mut per_line_policy=fs::read_to_string(&per_line).unwrap();
    scintilla_per_line_markers_sources::replace(&mut per_line_policy,Path::new(&manifest),&output);
    scintilla_per_line_int_control_sources::replace(&mut per_line_policy,Path::new(&manifest),&output);
    scintilla_per_line_annotation_control_sources::replace(&mut per_line_policy,Path::new(&manifest),&output);
    fs::write(&per_line,per_line_policy).unwrap();
    let selection = scintilla_selection_sources::prepare(repository, &output);
    scintilla_selection_defaults_sources::postprocess(&selection,&adapter_selectors[2],&output);
    let edit_model = scintilla_edit_model_sources::prepare(repository, Path::new(&manifest), &output);
    scintilla_marker_drawing_sources::postprocess(&line_marker,Path::new(&manifest),&output);
    scintilla_engine_defaults_sources::postprocess(&cell_buffer,&edit_model,&line_marker,repository,&output);
    scintilla_engine_defaults_sources::editor(&editor,&output);
    let (key_map, scintilla_base) = scintilla_key_map_sources::prepare(repository, Path::new(&manifest), &output);
    let mut base_policy = fs::read_to_string(&scintilla_base).expect("read copied base source");
    scintilla_base_sources::replace(&mut base_policy, Path::new(&manifest), &output);
    scintilla_base_extra_sources::replace(&mut base_policy, Path::new(&manifest), &output);
    scintilla_base_shell_sources::replace(&mut base_policy, Path::new(&manifest), &output);
    scintilla_lex_state_sources::replace(&mut base_policy, Path::new(&manifest), &output);
    scintilla_base_calltip_sources::replace(&mut base_policy, Path::new(&manifest), &output);
    scintilla_base_completion_start_sources::replace(&mut base_policy, Path::new(&manifest), &output);
    scintilla_base_dispatch_sources::replace(&mut base_policy, Path::new(&manifest), &output);
    fs::write(&scintilla_base, base_policy).expect("write native base policy bindings");
    let undo_history = scintilla_undo_sources::prepare(repository, &output);
    scintilla_undo_remaining_sources::postprocess(&undo_history,Path::new(&manifest),&output);
    let view_style = scintilla_view_caret_sources::prepare(repository, &output);
    scintilla_view_constructor_sources::postprocess(&view_style,Path::new(&manifest),&output);
    let margin_view = scintilla_wrap_marker_sources::prepare(repository, &output);
    generate_profiles(&repository.join("PowerEditor/src"));
    generate_themes(&repository.join("PowerEditor/installer/themes"));
    localization::generate(&repository.join("PowerEditor/installer/nativeLang"));
    scintilla_keymap::generate(repository);
    unicode_search_table::generate(&repository.join("scintilla/src/CaseConvert.cxx"));
    word_boundary_table::generate(&repository.join("scintilla/src/CharacterCategoryMap.cxx"));
    let scintilla = repository.join("scintilla");
    let lexilla = repository.join("lexilla");
    let boost = repository.join("boostregex");
    let include = scintilla.join("include");
    let core = scintilla.join("src");
    let windows = scintilla.join("win32");
    let lexer_access_headers = lexer_access_sources::prepare(repository, &output);
    lexer_options_sources::prepare(repository, Path::new(&manifest), &lexer_access_headers);
    lexer_character_set_sources::prepare(repository, Path::new(&manifest), &lexer_access_headers);
    lexer_shared_sources::prepare(repository, Path::new(&manifest), &lexer_access_headers);
    lexer_inline_header_sources::postprocess(repository,Path::new(&manifest),&lexer_access_headers);
    lexer_support_remaining_sources::header(repository,Path::new(&manifest),&lexer_access_headers);
    lexer_substyles_control_sources::header(Path::new(&manifest),&lexer_access_headers);
    lexer_sparse_control_sources::header(Path::new(&manifest),&lexer_access_headers);
    // Generated TUs and reference harnesses search OUT before the owned ABI
    // headers; publish the fully composed OptionSet there as the common view.
    fs::copy(lexer_access_headers.join("OptionSet.h"),output.join("OptionSet.h"))
        .expect("publish final option policy header");
    scintilla_editor_dispatch_math_sources::postprocess(&editor);
    scintilla_document_last_child_control_sources::postprocess(&document,Path::new(&manifest),&output);
    scintilla_cell_position_residual_sources::postprocess(&cell_buffer,&position_layout,repository,Path::new(&manifest),&output);
    scintilla_dead_helpers_sources::postprocess(&editor,&document,&position_layout,&output);
    let lexer_include = lexilla.join("include");
    let lexer_support = lexilla.join("lexlib");
    let lexers = lexilla.join("lexers");
    let lexer_core = lexilla.join("src");
    let rust_source = generate_rust_lexer(
        &lexers.join("LexRust.cxx"),
        &Path::new(&manifest).join("engine/rust_lexer_bridge.cxx"),
        &output,
    );
    let cpp_source = cpp_lexer::generate(
        &lexers.join("LexCPP.cxx"),
        &Path::new(&manifest).join("engine/cpp_lexer_bridge.cxx"),
        &output,
    );
    let html_source = html_lexer::generate_html_lexer(
        &lexers.join("LexHTML.cxx"),
        &Path::new(&manifest).join("engine/html_lexer_bridge.cxx"),
        &output,
    );
    let python_source = python_lexer::generate(
        &lexers.join("LexPython.cxx"),
        &Path::new(&manifest).join("engine/python_lexer_bridge.cxx"),
        &output,
    );
    let additional_lexers = ported_lexers::sources(repository, Path::new(&manifest), &output);
    let count_stream_adapter=scintilla_document_count_stream_sources::generate(Path::new(&manifest),&output);
    let core_adapters = [
        "scintilla_dbcs.cxx",
        "scintilla_document_segments.cxx",
        "scintilla_fold_marker.cxx",
        "scintilla_geometry.cxx",
        "scintilla_unique_string.cxx",
        "scintilla_representations.cxx",
        "scintilla_x_positions.cxx",
    ]
    .map(|name| Path::new(&manifest).join("engine").join(name));
    for source in &core_adapters {
        println!("cargo:rerun-if-changed={}", source.display());
    }
    for header in [
        "scintilla_document_columns.h",
        "scintilla_document_count.h",
        "scintilla_ffi_exceptions.h",
        "scintilla_line_wrap_ffi.h",
        "scintilla_position_cache_ffi.h",
        "scintilla_x_positions_ffi.h",
    ] {
        let source = Path::new(&manifest).join("engine").join(header);
        println!("cargo:rerun-if-changed={}", source.display());
    }
    let rust_lexers = [
        "asn1_lexer.cxx",
        "batch_lexer.cxx",
        "cmake_lexer.cxx",
        "conf_lexer.cxx",
        "crontab_lexer.cxx",
        "csound_lexer.cxx",
        "diff_lexer.cxx",
        "escript_lexer.cxx",
        "plm_lexer.cxx",
        "lout_lexer.cxx",
        "lisp_lexer.cxx",
        "eiffel_lexer.cxx",
        "bibtex_lexer.cxx",
        "bullant_lexer.cxx",
        "stata_lexer.cxx",
        "ave_lexer.cxx",
        "gap_lexer.cxx",
        "asy_lexer.cxx",
        "apdl_lexer.cxx",
        "sas_lexer.cxx",
        "avs_lexer.cxx",
        "gui4cli_lexer.cxx",
        "dmis_lexer.cxx",
        "specman_lexer.cxx",
        "dmap_lexer.cxx",
        "pov_lexer.cxx",
        "opal_lexer.cxx",
        "sml_lexer.cxx",
        "edifact_lexer.cxx",
        "sinex_lexer.cxx",
        "metapost_lexer.cxx",
        "tal_lexer.cxx",
        "sttxt_lexer.cxx",
        "vb_lexer.cxx",
        "cil_lexer.cxx",
        "scriptol_lexer.cxx",
        "flagship_lexer.cxx",
        "tcl_lexer.cxx",
        "a68k_lexer.cxx",
        "ps_lexer.cxx",
        "x12_lexer.cxx",
        "ada_lexer.cxx",
        "mssql_lexer.cxx",
        "rebol_lexer.cxx",
        "search_result_lexer.cxx",
        "forth_lexer.cxx",
        "inno_lexer.cxx",
        "json_lexer.cxx",
        "kix_lexer.cxx",
        "lot_lexer.cxx",
        "make_lexer.cxx",
        "maxima_lexer.cxx",
        "mmixal_lexer.cxx",
        "plain_lexer.cxx",
        "po_lexer.cxx",
        "powershell_lexer.cxx",
        "props_lexer.cxx",
        "r_lexer.cxx",
        "registry_lexer.cxx",
        "smalltalk_lexer.cxx",
        "sorcus_lexer.cxx",
        "spice_lexer.cxx",
        "yaml_lexer.cxx",
    ]
    .map(|name| Path::new(&manifest).join("engine").join(name));
    // An adapter moved to Rust is deleted; the catalogue fails to link if its
    // module is neither here nor in engine/rust_lexer_modules.txt.
    let rust_lexers: Vec<_> = rust_lexers.into_iter().filter(|path| path.exists()).collect();
    for lexer in &rust_lexers {
        println!("cargo:rerun-if-changed={}", lexer.display());
    }
    for directory in [
        &include,
        &core,
        &windows,
        &boost,
        &lexer_include,
        &lexer_support,
        &lexers,
        &lexer_core,
    ] {
        println!("cargo:rerun-if-changed={}", directory.display());
    }

    let mut native = cc::Build::new();
    // Rust controllers preserve the native release ABI, including C++ operand
    // order observed by reentrant callbacks. Keep that native contract stable
    // when Rust debug assertions and overflow checks are enabled as well.
    native
        .cpp(true)
        .opt_level(3)
        .std("c++17")
        .include(include)
        .include(repository)
        .include(&output)
        .include(Path::new(&manifest).join("engine"))
        .include(repository.join("PowerEditor/src/MISC/PluginsManager"))
        .include(&core)
        .include(&windows)
        .include(&boost)
        .include(lexer_include)
        .include(&lexer_access_headers)
        .include(&lexer_support)
        .define("SCI_OWNREGEX", None)
        .define("LEXILLA_NO_EXPORT", None)
        .define("NDEBUG", None)
        .warnings(false);

    let compiler = native.get_compiler();
    if compiler.is_like_msvc() {
        native.flag("/utf-8").flag("/EHsc");
    } else if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        // Rust's GNU target supplies a static GCC runtime. Link C++ statically too,
        // so Scintilla and libstdc++ use the same emulated thread-local storage.
        let library = compiler
            .to_command()
            .arg("-print-file-name=libstdc++.a")
            .output()
            .expect("locate MinGW libstdc++");
        let path = String::from_utf8(library.stdout).expect("decode MinGW libstdc++ path");
        let archive = Path::new(path.trim());
        assert!(
            library.status.success() && archive.is_file(),
            "MinGW libstdc++.a is required"
        );
        println!(
            "cargo:rustc-link-search=native={}",
            archive.parent().expect("MinGW library directory").display()
        );
        native.cpp_link_stdlib_static(true);
    }

    // These are the same core and Windows files used by the original static build.
    let unported_core=cxx_sources(&core).into_iter().filter(|source| {
        source.file_name().is_none_or(|name| {
            name != "UniConversion.cxx"
                && name != "EditModel.cxx"
                && name != "KeyMap.cxx"
                && name != "UniqueString.cxx"
                && name != "ScintillaBase.cxx"
                && name != "RESearch.cxx"
                && name != "CaseConvert.cxx"
                && name != "CellBuffer.cxx"
                && name != "ChangeHistory.cxx"
                && name != "CharacterCategoryMap.cxx"
                && name != "CharClassify.cxx"
                && name != "CaseFolder.cxx"
                && name != "CharacterType.cxx"
                && name != "ContractionState.cxx"
                && name != "DBCS.cxx"
                && name != "Decoration.cxx"
                && name != "Document.cxx"
                && name != "EditView.cxx"
                && name != "Editor.cxx"
                && name != "LineMarker.cxx"
                && name != "MarginView.cxx"
                && name != "PerLine.cxx"
                && name != "Geometry.cxx"
                && name != "XPM.cxx"
                && name != "Indicator.cxx"
                && name != "RunStyles.cxx"
                && name != "Style.cxx"
                && name != "AutoComplete.cxx"
                && name != "CallTip.cxx"
                && name != "PositionCache.cxx"
                && name != "UndoHistory.cxx"
                && name != "ViewStyle.cxx"
                && name != "Selection.cxx"
        })
    }).collect::<Vec<_>>();
    assert!(unported_core.is_empty(),"Unported production core sources: {unported_core:?}");
    native.files(core_adapters);
    let plugin_callbacks = Path::new(&manifest).join("engine/plugin_callbacks.cxx");
    println!("cargo:rerun-if-changed={}", plugin_callbacks.display());
    println!("cargo:rerun-if-changed={}", repository.join("PowerEditor/src/MISC/PluginsManager/PluginInterface.h").display());
    // x64 stops plugin C++ exceptions in Rust (src/plugin_ffi.rs); ARM64 keeps
    // the native guard until the Rust one is validated there.
    if env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("aarch64") {
        native.file(plugin_callbacks);
    }
    native.file(images_adapter);
    native.files(unicode_trim_adapters);
    native.files(storage_adapters);
    native.files(line_storage_adapters);
    native.file(undo_policy_adapter);
    native.files(loader_cache_adapters);
    native.file(run_styles_adapter);
    native.file(wrap_adapter);
    native.file(count_stream_adapter);
    native.file(call_tip_adapter);
    native.file(style_adapter);
    native.file(scaled_vector_adapter);
    native.files(adapter_selectors);
    native.file(change_history_adapter);
    native.file(annotations_adapter);
    native.file(autocomplete_adapter);
    native.file(character_adapter);
    native.file(indicator_adapter);
    native.file(cell_buffer);
    native.file(document);
    native.file(output.join("notex_scintilla_document_eol.cxx"));
    native.file(document_columns);
    native.file(document_decode);
    native.file(scintilla_windows);
    native.file(windows_hanja);
    native.file(edit_view);
    native.file(editor);
    native.file(line_marker);
    native.file(margin_view);
    native.file(per_line);
    native.file(position_layout);
    native.file(undo_history);
    native.file(view_style);
    native.file(selection);
    native.file(edit_model);
    native.file(key_map);
    native.file(scintilla_base);
    native.files(
        [
            "ListBox.cxx",
            "PlatWin.cxx",
            "SurfaceD2D.cxx",
            "SurfaceGDI.cxx",
        ]
        .map(|file| {
            let original=windows.join(file);
            println!("cargo:rerun-if-changed={}",original.display());
            let generated=output.join(format!("notex_windows_{file}"));
            fs::copy(original,&generated).expect("copy Windows TU for shared generated platform header");
            if file=="SurfaceGDI.cxx" {
                scintilla_windows_gdi_state_sources::postprocess(&generated, Path::new(&manifest), &output);
                scintilla_windows_gdi_text_sources::postprocess(&generated, Path::new(&manifest), &output);
                scintilla_windows_gdi_draw_sources::postprocess(&generated, Path::new(&manifest), &output);
            }
            if file=="ListBox.cxx" {
                scintilla_listbox_items_sources::postprocess(&generated, Path::new(&manifest), &output);
                scintilla_listbox_geometry_sources::postprocess(&generated, Path::new(&manifest), &output);
                scintilla_listbox_measure_sources::postprocess(&generated, Path::new(&manifest), &output);
                scintilla_listbox_draw_sources::postprocess(&generated, Path::new(&manifest), &output);
                scintilla_listbox_window_sources::postprocess(&generated, Path::new(&manifest), &output);
                scintilla_listbox_lifecycle_sources::postprocess(&generated, Path::new(&manifest), &output);
            }
            if file=="PlatWin.cxx" {
                scintilla_windows_platform_dpi_sources::postprocess(&generated, Path::new(&manifest), &output);
                scintilla_windows_platform_resources_sources::postprocess(&generated, Path::new(&manifest), &output);
                scintilla_windows_platform_geometry_sources::postprocess(&generated, Path::new(&manifest), &output);
                scintilla_windows_platform_cursor_sources::postprocess(&generated,Path::new(&manifest),&output);
            }
            if file=="SurfaceD2D.cxx" {
                scintilla_windows_d2d_state_sources::postprocess(&generated, Path::new(&manifest), &output);
                scintilla_windows_d2d_draw_sources::postprocess(&generated, Path::new(&manifest), &output);
                scintilla_windows_d2d_bitmap_sources::postprocess(&generated,Path::new(&manifest),&output);
                scintilla_windows_d2d_text_sources::postprocess(&generated,Path::new(&manifest),&output);
                scintilla_windows_d2d_font_sources::postprocess(&generated,Path::new(&manifest),&output);
                scintilla_windows_d2d_blob_sources::postprocess(&generated,Path::new(&manifest),&output);
                scintilla_windows_d2d_layout_sources::postprocess(&generated,Path::new(&manifest),&output);
                scintilla_windows_d2d_global_sources::postprocess(&generated,Path::new(&manifest),&output);
            }
            generated
        }),
    );
    let regex_adapter = Path::new(&manifest).join("engine/rust_regex_search.cxx");
    println!("cargo:rerun-if-changed={}", regex_adapter.display());
    println!("cargo:rerun-if-changed={}", Path::new(&manifest).join("engine/rust_regex_ffi.h").display());
    native.file(regex_adapter);
    native.files(cxx_sources(&lexer_support).into_iter().filter(|source| {
        !matches!(source.file_name().and_then(|name| name.to_str()),
            Some("PropSetSimple.cxx" | "CharacterSet.cxx" | "InList.cxx" | "CharacterCategory.cxx" | "WordList.cxx"
                | "LexerBase.cxx" | "DefaultLexer.cxx" | "LexerModule.cxx" | "LexerSimple.cxx"
                | "Accessor.cxx" | "LexAccessor.cxx" | "StyleContext.cxx"))
    }));
    let support_adapter = Path::new(&manifest).join("engine/lexilla_support.cxx");
    println!("cargo:rerun-if-changed={}", support_adapter.display());
    native.file(support_adapter);
    word_boundary_table::verify_lexilla_equivalence(
        &core.join("CharacterCategoryMap.cxx"), &lexer_support.join("CharacterCategory.cxx"));
    let category_adapter = lexer_support_remaining_sources::character(Path::new(&manifest),&output);
    println!("cargo:rerun-if-changed={}", category_adapter.display());
    native.file(category_adapter);
    let word_list_adapter = wordlist_controller_sources::generate(Path::new(&manifest),&output);
    println!("cargo:rerun-if-changed={}", word_list_adapter.display());
    native.file(word_list_adapter);
    let lexer_base_adapter = lexer_base_controller_sources::generate(Path::new(&manifest),&output);
    println!("cargo:rerun-if-changed={}", lexer_base_adapter.display());
    native.file(lexer_base_adapter);
    let lexer_access_adapter = lexer_access_controller_sources::generate(Path::new(&manifest),&output);
    println!("cargo:rerun-if-changed={}", lexer_access_adapter.display());
    native.file(lexer_access_adapter);
    // These catalogue entries are supplied by the Rust lexer adapters.
    let original_lexers: Vec<_> = cxx_sources(&lexers)
        .into_iter()
        .filter(|path| {
            if ported_lexers::contains(path) {
                return false;
            }
            path.file_name().is_none_or(|name| {
                name != "LexCPP.cxx"
                    && name != "LexHTML.cxx"
                    && name != "LexPython.cxx"
                    && name != "LexAsn1.cxx"
                    && name != "LexBatch.cxx"
                    && name != "LexCmake.cxx"
                    && name != "LexConf.cxx"
                    && name != "LexDiff.cxx"
                    && name != "LexForth.cxx"
                    && name != "LexInno.cxx"
                    && name != "LexIndent.cxx"
                    && name != "LexJSON.cxx"
                    && name != "LexKix.cxx"
                    && name != "LexMake.cxx"
                    && name != "LexMaxima.cxx"
                    && name != "LexNull.cxx"
                    && name != "LexPO.cxx"
                    && name != "LexPowerShell.cxx"
                    && name != "LexProps.cxx"
                    && name != "LexR.cxx"
                    && name != "LexRegistry.cxx"
                    && name != "LexRust.cxx"
                    && name != "LexSmalltalk.cxx"
                    && name != "LexSorcus.cxx"
                    && name != "LexSpice.cxx"
                    && name != "LexCrontab.cxx"
                    && name != "LexMPT.cxx"
                    && name != "LexMMIXAL.cxx"
                    && name != "LexCsound.cxx"
                    && name != "LexEScript.cxx"
                    && name != "LexPLM.cxx"
                    && name != "LexLout.cxx"
                    && name != "LexLisp.cxx"
                    && name != "LexEiffel.cxx"
                    && name != "LexBibTeX.cxx"
                    && name != "LexBullant.cxx"
                    && name != "LexStata.cxx"
                    && name != "LexAVE.cxx"
                    && name != "LexGAP.cxx"
                    && name != "LexASY.cxx"
                    && name != "LexAPDL.cxx"
                    && name != "LexSAS.cxx"
                    && name != "LexAVS.cxx"
                    && name != "LexGui4Cli.cxx"
                    && name != "LexDMIS.cxx"
                    && name != "LexSpecman.cxx"
                    && name != "LexDMAP.cxx"
                    && name != "LexPOV.cxx"
                    && name != "LexOpal.cxx"
                    && name != "LexSML.cxx"
                    && name != "LexCaml.cxx"
                    && name != "LexEDIFACT.cxx"
                    && name != "LexSINEX.cxx"
                    && name != "LexMetapost.cxx"
                    && name != "LexTAL.cxx"
                    && name != "LexTACL.cxx"
                    && name != "LexSTTXT.cxx"
                    && name != "LexVB.cxx"
                    && name != "LexCIL.cxx"
                    && name != "LexScriptol.cxx"
                    && name != "LexFlagship.cxx"
                    && name != "LexTCL.cxx"
                    && name != "LexA68k.cxx"
                    && name != "LexPS.cxx"
                    && name != "LexX12.cxx"
                    && name != "LexAda.cxx"
                    && name != "LexMSSQL.cxx"
                    && name != "LexRebol.cxx"
                    && name != "LexSearchResult.cxx"
                    && name != "LexTOML.cxx"
                    && name != "LexYAML.cxx"
            })
        })
        .collect();
    assert!(
        original_lexers.is_empty(),
        "Unported production lexer sources: {original_lexers:?}"
    );
    let rewrite_lexer=|path:&Path|{
        let path=native_lexer_policy_sources::generate(path,Path::new(&manifest),&output);
        let path=lexer_keyword_extra_sources::generate(&path,Path::new(&manifest),&output);
        let path=lexer_span_policy_sources::generate(&path,Path::new(&manifest),&output);
        let path=lexer_front_controllers_sources::generate(&path,Path::new(&manifest),&output);
        let path=lexer_tail_controllers_sources::generate(&path,Path::new(&manifest),&output);
        let path=lexer_front_helpers_sources::generate(&path,Path::new(&manifest),&output);
        let path=lexer_derived_properties_sources::generate(&path,Path::new(&manifest),&output);
        let path=lexer_getter_residual_sources::generate(&path,Path::new(&manifest),&output);
        let path=lexer_metadata_extras_sources::generate(&path,Path::new(&manifest),&output);
        let path=lexer_front_defaults_sources::generate(&path,Path::new(&manifest),&output);
        let path=lexer_constructor_extras_sources::generate(&path,Path::new(&manifest),&output);
        
        lexer_initial_style_sources::generate(&path,Path::new(&manifest),&output)
    };
    let rust_lexers=rust_lexers.into_iter().map(|path|rewrite_lexer(&path)).collect::<Vec<_>>();
    let additional_lexers=additional_lexers.into_iter().map(|path|rewrite_lexer(&path)).collect::<Vec<_>>();
    let rust_source=rewrite_lexer(&rust_source);
    let cpp_source=rewrite_lexer(&cpp_source);
    let html_source=rewrite_lexer(&html_source);
    let python_source=rewrite_lexer(&python_source);
    scintilla_dead_helpers_sources::lexer(&rust_source,&output);
    native.files(rust_lexers);
    native.files(additional_lexers);
    native.file(rust_source);
    native.file(cpp_source);
    native.file(html_source);
    native.file(python_source);
    native.file(lexer_catalogue::generate(repository, Path::new(&manifest), &output));
    encoding_model_sources::verify(repository, Path::new(&manifest));
    let product_sources=native.get_files().map(|path|path.to_string_lossy().into_owned()).collect::<Vec<_>>();
    fs::write(output.join("notex_product_sources.txt"),product_sources.join("\n")).expect("write active native source inventory");
    // The product's native translation units may only decrease while the
    // C++ engine is removed (CPP_REMOVAL_PLAN.md). Lower the limit in every
    // change that removes units; ARM64 still compiles the plugin guard.
    const NATIVE_UNIT_LIMIT: usize = 185;
    let limit = NATIVE_UNIT_LIMIT + usize::from(env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("aarch64"));
    assert!(
        product_sources.len() <= limit,
        "the product compiles {} native units, more than the limit {limit}",
        product_sources.len()
    );
    lexer_reference_tests::build(repository, Path::new(&manifest), &output);
    native.compile("notex_editor_engines");

    for library in [
        "advapi32", "gdi32", "imm32", "ole32", "oleaut32", "user32", "uuid",
    ] {
        println!("cargo:rustc-link-lib={library}");
    }
}

fn generate_rust_lexer(original: &Path, bridge: &Path, output: &Path) -> PathBuf {
    println!("cargo:rerun-if-changed={}", original.display());
    println!("cargo:rerun-if-changed={}", bridge.display());
    let original = fs::read_to_string(original).expect("read the original Rust lexer ABI");
    // The prefix contains only native ABI declarations and metadata. Keep the
    // source as the authority for option names, keyword lists and style IDs.
    let (prefix, _) = original
        .split_once("static bool IsWhitespace(int c)")
        .expect("locate the Rust lexer policy boundary");
    assert!(prefix.contains("LexerRust::WordListSet"));
    let mut source = prefix.replace(
        "if (n < NUM_RUST_KEYWORD_LISTS)",
        "if (n >= 0 && n < NUM_RUST_KEYWORD_LISTS)",
    );
    source.push_str(&fs::read_to_string(bridge).expect("read the Rust lexer adapter"));
    let path = output.join("notex_rust_lexer.cxx");
    fs::write(&path, source).expect("write the Rust lexer adapter with original metadata");
    path
}

fn generate_themes(directory: &Path) {
    println!("cargo:rerun-if-changed={}", directory.display());
    let mut themes = fs::read_dir(directory)
        .expect("read bundled themes")
        .map(|entry| entry.expect("read bundled theme entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "xml"))
        .collect::<Vec<_>>();
    themes.sort_by_key(|path| path.file_name().unwrap().to_ascii_lowercase());

    let mut source = String::from("static BUNDLED_THEMES: &[(&str, &str)] = &[\n");
    for theme in themes {
        let label = theme
            .file_stem()
            .and_then(|name| name.to_str())
            .expect("theme filename");
        writeln!(
            source,
            "({label:?}, include_str!({:?})),",
            theme.to_str().expect("theme path")
        )
        .unwrap();
    }
    source.push_str("];\n");
    let out_dir = env::var_os("OUT_DIR").expect("Cargo output directory");
    fs::write(Path::new(&out_dir).join("bundled_themes.rs"), source)
        .expect("write bundled theme index");
}

fn cxx_sources(directory: &Path) -> Vec<PathBuf> {
    let mut sources = fs::read_dir(directory)
        .expect("read native source directory")
        .map(|entry| entry.expect("read native source entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "cxx"))
        .collect::<Vec<_>>();
    sources.sort();
    sources
}

#[derive(Default)]
struct Language {
    extensions: String,
    keywords: BTreeMap<String, String>,
}

struct WordStyle {
    id: u8,
    foreground: Option<u32>,
    background: Option<u32>,
    font_flags: u8,
}

fn read_model(directory: &Path, filename: &str) -> String {
    let path = directory.join(filename);
    println!("cargo:rerun-if-changed={}", path.display());
    fs::read_to_string(path).unwrap_or_else(|error| panic!("read {filename}: {error}"))
}

fn attribute(node: &BytesStart<'_>, name: &str) -> Option<String> {
    node.try_get_attribute(name)
        .expect("valid model XML attributes")
        .map(|attr| {
            attr.normalized_value(XmlVersion::Explicit1_0)
                .expect("valid model XML attribute value")
                .into_owned()
        })
}

fn languages(xml: &str) -> BTreeMap<String, Language> {
    let mut reader = Reader::from_str(xml);
    let mut languages = BTreeMap::<String, Language>::new();
    let mut active = String::new();
    loop {
        match reader.read_event().expect("valid langs.model.xml") {
            Event::Start(node) | Event::Empty(node) if node.name().as_ref() == "Language" => {
                active = attribute(&node, "name").expect("language name");
                languages.insert(
                    active.clone(),
                    Language {
                        extensions: attribute(&node, "ext").unwrap_or_default(),
                        ..Language::default()
                    },
                );
            }
            Event::Start(node) if node.name().as_ref() == "Keywords" => {
                let name = attribute(&node, "name").expect("keyword list name");
                let text = reader.read_text(node.name()).expect("keyword text");
                let text = text.xml_content(XmlVersion::Explicit1_0);
                let text = unescape(&text).expect("valid keyword text");
                if !text.trim().is_empty() {
                    languages
                        .get_mut(&active)
                        .expect("language for keyword list")
                        .keywords
                        .insert(name, text.into_owned());
                }
            }
            Event::Eof => return languages,
            _ => {}
        }
    }
}

fn styles(xml: &str) -> BTreeMap<String, Vec<WordStyle>> {
    let mut reader = Reader::from_str(xml);
    let mut styles = BTreeMap::<String, Vec<WordStyle>>::new();
    let mut active = String::new();
    loop {
        match reader.read_event().expect("valid stylers.model.xml") {
            Event::Start(node) if node.name().as_ref() == "LexerType" => {
                active = attribute(&node, "name").expect("style language name");
                styles.insert(active.clone(), Vec::new());
            }
            Event::Start(node) | Event::Empty(node) if node.name().as_ref() == "WordsStyle" => {
                let Some(language_styles) = styles.get_mut(&active) else {
                    continue;
                };
                let id = attribute(&node, "styleID")
                    .expect("style ID")
                    .parse()
                    .expect("numeric style ID");
                let font_flags = attribute(&node, "fontStyle")
                    .and_then(|flags| flags.parse().ok())
                    .unwrap_or(0);
                let color_flags = attribute(&node, "colorStyle")
                    .and_then(|flags| flags.parse::<u8>().ok())
                    .unwrap_or(3);
                let color = |name, flag| {
                    (color_flags & flag != 0)
                        .then(|| {
                            attribute(&node, name).map(|rgb| {
                                let rgb = u32::from_str_radix(&rgb, 16).expect("hex style color");
                                ((rgb & 0xff) << 16) | (rgb & 0xff00) | (rgb >> 16)
                            })
                        })
                        .flatten()
                };
                language_styles.push(WordStyle {
                    id,
                    foreground: color("fgColor", 1),
                    background: color("bgColor", 2),
                    font_flags,
                });
            }
            Event::End(node) if node.name().as_ref() == "LexerType" => active.clear(),
            Event::Eof => return styles,
            _ => {}
        }
    }
}

#[derive(Clone, Copy)]
struct LexerName<'a> {
    short: &'a str,
    long: &'a str,
    lexer: &'a str,
    symbol: &'a str,
}

fn lexer_names(source: &str) -> BTreeMap<&str, LexerName<'_>> {
    let (_, table) = source
        .split_once("ScintillaEditView::_langNameInfoArray[L_EXTERNAL + 1] = {")
        .expect("original lexer name table");
    let (table, _) = table.split_once("\n};").expect("end of lexer name table");
    table
        .lines()
        .filter_map(|line| {
            let entry = line.trim().strip_prefix("{L\"")?;
            let (language, rest) = entry.split_once('"')?;
            let (_, rest) = rest.split_once("L\"")?;
            let (short, rest) = rest.split_once('"')?;
            let (_, rest) = rest.split_once("L\"")?;
            let (long, rest) = rest.split_once('"')?;
            let (rest, _) = rest.split_once("\"}")?;
            let (prefix, lexer) = rest.rsplit_once('"')?;
            let (_, symbol) = prefix.trim().trim_end_matches(',').rsplit_once(',')?;
            Some((
                language,
                LexerName {
                    short,
                    long,
                    lexer,
                    symbol: symbol.trim(),
                },
            ))
        })
        .collect()
}

fn legacy_language_ids(header: &str) -> BTreeMap<&str, usize> {
    let (_, declaration) = header.split_once("enum LangType {").expect("LangType enum");
    let (declaration, _) = declaration.split_once("};").expect("end of LangType enum");
    declaration
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(|line| line.trim_end().trim_end_matches('\\').split(','))
        .map(str::trim)
        .filter(|symbol| !symbol.is_empty())
        .enumerate()
        .map(|(id, symbol)| (symbol, id))
        .collect()
}

fn generate_profiles(directory: &Path) {
    let language_xml = read_model(directory, "langs.model.xml");
    let languages = languages(&language_xml);
    let styles = styles(&read_model(directory, "stylers.model.xml"));
    let source = read_model(directory, "ScintillaComponent/ScintillaEditView.cpp");
    let lexer_names = lexer_names(&source);
    let header = read_model(directory, "MISC/PluginsManager/Notepad_plus_msgs.h");
    let legacy_ids = legacy_language_ids(&header);
    let menu_header = read_model(directory, "menuCmdID.h");
    let parameters = read_model(directory, "Parameters.cpp");
    let mut profiles = String::from("static LANGUAGES: &[Language] = &[\n");
    for (name, language) in &languages {
        if language.extensions.is_empty() || name == "normal" {
            continue;
        }
        let LexerName {
            short: label,
            lexer,
            symbol,
            ..
        } = lexer_names[name.as_str()];
        let legacy_id = legacy_ids[symbol];
        let (lexer, style_names): (_, &[&str]) = match name.as_str() {
            "asp" | "html" | "jsp" | "php" => ("hypertext", &["html", "javascript", "php", "asp"]),
            "json5" => (lexer, &["json"]),
            _ => (lexer, &[name]),
        };
        let mut keywords = BTreeMap::<usize, &str>::new();
        if lexer == "hypertext" {
            for &(slot, language, class) in HYPERTEXT_KEYWORDS {
                keywords.insert(slot, &languages[language].keywords[class]);
            }
        } else {
            let keyword_source = if name == "json5" {
                &languages["json"]
            } else {
                language
            };
            for (class, words) in &keyword_source.keywords {
                if let Some(slot) = keyword_index(lexer, class) {
                    keywords.insert(slot, words);
                }
            }
            if matches!(lexer, "cpp" | "objc") && name != "rc" {
                keywords
                    .entry(2)
                    .or_insert(&languages["cpp"].keywords["type2"]);
            }
        }

        writeln!(
            profiles,
            "Language {{ name: {name:?}, label: {label:?}, legacy_id: {legacy_id}, lexer: c{lexer:?}, extensions: {:?}, keywords: &[",
            language.extensions
        )
        .unwrap();
        for (slot, words) in keywords {
            writeln!(profiles, "({slot}, c{words:?}),").unwrap();
        }
        profiles.push_str("], styles: &[\n");
        for style_name in style_names {
            for style in styles.get(*style_name).into_iter().flatten() {
                writeln!(
                    profiles,
                    "Style {{ id: {}, foreground: {:?}, background: {:?}, font_flags: {} }},",
                    style.id, style.foreground, style.background, style.font_flags
                )
                .unwrap();
            }
        }
        profiles.push_str("] },\n");
    }
    profiles.push_str("];\n");
    profiles.push_str("static LANGUAGE_EXTENSION_ORDER: &[&str] = &[\n");
    let mut reader = Reader::from_str(&language_xml);
    loop {
        match reader.read_event().expect("valid langs.model.xml") {
            Event::Start(node) | Event::Empty(node) if node.name().as_ref() == "Language" => {
                let name = attribute(&node, "name").expect("language name");
                writeln!(profiles, "{name:?},").unwrap();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    profiles.push_str("];\n");
    profiles.push_str("static LEGACY_LANGUAGE_MENU: &[(u16, isize)] = &[\n");
    for (command, id) in legacy_language_menu(&menu_header, &parameters, &legacy_ids) {
        writeln!(profiles, "({command}, {id}),").unwrap();
    }
    profiles.push_str("];\n");
    profiles.push_str("static LEGACY_LANGUAGE_NAMES: &[(&str, &str)] = &[\n");
    let names_by_symbol: BTreeMap<_, _> = lexer_names
        .values()
        .map(|entry| (legacy_ids[entry.symbol], (entry.short, entry.long)))
        .collect();
    for id in 0..=legacy_ids["L_EXTERNAL"] {
        let (short, long) = names_by_symbol[&id];
        writeln!(profiles, "({short:?}, {long:?}),").unwrap();
    }
    profiles.push_str("];\n");
    for (name, symbol) in [
        ("LEGACY_PLAIN_TEXT", "L_TEXT"),
        ("LEGACY_USER_LANGUAGE", "L_USER"),
    ] {
        writeln!(profiles, "const {name}: isize = {};", legacy_ids[symbol]).unwrap();
    }
    profiles.push_str("static PHP_SUBSTYLE_KEYWORDS: &[(usize, &CStr)] = &[\n");
    for (class, words) in &languages["php"].keywords {
        if let Some(number) = class.strip_prefix("substyle") {
            let offset = number.parse::<usize>().expect("PHP substyle index") - 1;
            writeln!(profiles, "({offset}, c{words:?}),").unwrap();
        }
    }
    profiles.push_str("];\n");
    let out_dir = env::var_os("OUT_DIR").expect("Cargo output directory");
    fs::write(Path::new(&out_dir).join("language_profiles.rs"), profiles)
        .expect("write lexer profiles");
}

fn legacy_language_menu(
    menu_header: &str,
    parameters: &str,
    language_ids: &BTreeMap<&str, usize>,
) -> BTreeMap<u16, usize> {
    let commands: BTreeMap<_, _> = menu_header
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            if fields.next()? != "#define" {
                return None;
            }
            let symbol = fields.next()?.strip_prefix("IDM_LANG_")?;
            let expression = line.split_once("(IDM_LANG +")?.1;
            let offset = expression.split_once(')')?.0.trim().parse::<u16>().ok()?;
            Some((symbol, 46_000 + offset))
        })
        .collect();
    let mapping = parameters
        .split_once("NppParameters::langTypeToCommandID(")
        .expect("original language menu mapping")
        .1;
    let mapping = mapping
        .split_once("return id;")
        .expect("end of original language menu mapping")
        .0;
    let mut active = None;
    let mut output = BTreeMap::new();
    for line in mapping.lines().map(str::trim) {
        if let Some(case) = line.strip_prefix("case ") {
            active = case
                .split_once(':')
                .and_then(|(name, _)| language_ids.get(name.trim()));
        } else if let Some((command, _)) = line
            .strip_prefix("id = IDM_LANG_")
            .and_then(|entry| entry.split_once(';'))
            && let Some(id) = active.take()
            && let Some(&command) = commands.get(command)
        {
            output.insert(command, *id);
        }
    }
    assert!(output.len() >= 90 && output.get(&46_016) == language_ids.get("L_TEXT"));
    output
}

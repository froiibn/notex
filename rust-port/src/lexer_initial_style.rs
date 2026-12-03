/// Reset a string that ended at the previous line before constructing StyleContext.
#[unsafe(no_mangle)]
pub extern "C" fn notex_lexer_initial_style(language: u32, style: i32) -> i32 {
    let terminal = match language {
        0 => 8,  // SCE_AVE_STRINGEOL
        1 => 11, // SCE_GAP_STRINGEOL
        2 => 15, // SCE_CSOUND_STRINGEOL
        _ => return style,
    };
    if style == terminal { 0 } else { style }
}

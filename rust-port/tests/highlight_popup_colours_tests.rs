use super::PopupColours;

#[test]
fn white_text_area_keeps_system_list_and_scintilla_call_tip() {
    assert_eq!(
        PopupColours::from_default(0x00_00_00, 0xff_ff_ff),
        PopupColours { list: None, call_tip: [0xff_ff_ff, 0x80_80_80, 0x80_00_00] }
    );
}

#[test]
fn dark_text_area_gets_a_darker_list_and_call_tip() {
    // Colours are COLORREF values (0x00BBGGRR).
    let colours = PopupColours::from_default(0x00_dc_dc_dc, 0x00_3f_3f_3f);
    assert_eq!(colours.list, Some([0x00_c8_c8_c8, 0x00_2b_2b_2b, 0x00_dc_dc_dc, 0x00_3f_3f_3f]));
    assert_eq!(colours.call_tip, [0x00_2b_2b_2b, 0x00_c8_c8_c8, 0x00_f0_f0_f0]);
}

#[test]
fn channels_saturate_and_black_is_lifted() {
    let colours = PopupColours::from_default(0x00_ff_10_f5, 0);
    assert_eq!(colours.list, Some([0x00_eb_00_e1, 0x00_14_14_14, 0x00_ff_10_f5, 0]));
    assert_eq!(colours.call_tip[2], 0x00_ff_24_ff);
    // A dark channel below 20 stops at zero rather than wrapping.
    assert_eq!(PopupColours::from_default(0, 0x00_30_05_30).list.unwrap()[1], 0x00_1c_00_1c);
}

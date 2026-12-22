//! Controls for imported editor options, committed with the parent Preferences.
use crate::view_settings::{CurrentLine, EolAppearance, FoldMarkers, Options, WrapIndent};
use std::{cell::RefCell, io, ptr::null};
use windows_sys::{
    Win32::{
        Foundation::HWND,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{BST_CHECKED, EM_SETLIMITTEXT},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

const CARET: i32 = 1300;
const BLINK: i32 = 1301;
const WRAP: i32 = 1302;
const LINE: i32 = 1303;
const FRAME: i32 = 1304;
const LEFT: i32 = 1305;
const RIGHT: i32 = 1306;
const DISTRACTION: i32 = 1307;
const FOLD: i32 = 1308;
const EOL: i32 = 1309;
const CHECKS: [&str; 13] = [
    "Scroll beyond last line",
    "Virtual space",
    "Show wrap markers",
    "Keep selection on right-click",
    "Show line numbers",
    "Show bookmark margin",
    "Show indentation guides",
    "Smooth font",
    "Editor border",
    "Copy/cut whole line with no selection",
    "Drag and drop selection",
    "Multiple selections",
    "Convert rectangular selection to multiple carets",
];
struct Dialog {
    initial: Options,
    result: Option<Options>,
}

pub(super) fn show(owner: HWND, initial: Options, rtl: bool) -> io::Result<Option<Options>> {
    let state = RefCell::new(Dialog {
        initial,
        result: None,
    });
    let template = template(rtl);
    let result = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
            template.as_ptr().cast(),
            owner,
            Some(dialog_proc),
            (&raw const state) as isize,
        )
    };
    if result == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(state.into_inner().result)
}

fn combo(window: HWND, id: i32, labels: &[&str], selected: usize) {
    for label in labels {
        let label = super::wide(&crate::ui_text::tr(label));
        super::send(window, id, CB_ADDSTRING, 0, label.as_ptr() as isize);
    }
    super::send(window, id, CB_SETCURSEL, selected, 0);
}

fn initialize(window: HWND, initial: Options) {
    combo(
        window,
        CARET,
        &crate::editor_settings::CARET_LABELS,
        usize::from(initial.caret_width.min(5)),
    );
    combo(
        window,
        WRAP,
        &["Fixed", "Aligned", "Indented"],
        initial.wrap_indent as usize,
    );
    combo(
        window,
        LINE,
        &["Off", "Highlight", "Frame"],
        initial.current_line as usize,
    );
    combo(
        window,
        FOLD,
        &["Simple", "Arrow", "Circle", "Box", "None"],
        initial.fold_markers as usize,
    );
    combo(
        window,
        EOL,
        &[
            "Plain",
            "Rounded",
            "Plain custom color",
            "Rounded custom color",
        ],
        initial.eol_appearance as usize,
    );
    for (id, value) in [
        (BLINK, u32::from(initial.caret_period)),
        (FRAME, u32::from(initial.current_line_frame_width)),
        (LEFT, u32::from(initial.text_padding.left)),
        (RIGHT, u32::from(initial.text_padding.right)),
        (
            DISTRACTION,
            u32::from(initial.text_padding.distraction_divisor),
        ),
    ] {
        super::send(window, id, EM_SETLIMITTEXT, 5, 0);
        super::set_text(window, id, &super::wide(&value.to_string()));
    }
    for (index, checked) in [
        initial.scroll_beyond_last_line,
        initial.virtual_space,
        initial.wrap_markers,
        initial.keep_selection_on_right_click,
        initial.show_line_numbers,
        initial.show_bookmark_margin,
        initial.show_indent_guides,
        initial.smooth_font,
        initial.border_edge,
        initial.line_copy_cut,
        initial.drag_selection,
        initial.multi_selection,
        initial.column_to_multi,
    ]
    .into_iter()
    .enumerate()
    {
        super::send(
            window,
            1310 + index as i32,
            BM_SETCHECK,
            if checked { BST_CHECKED as usize } else { 0 },
            0,
        );
    }
}

fn number(window: HWND, id: i32, min: u32, max: u32, label: &str) -> io::Result<u32> {
    let mut buffer = [0; 12];
    String::from_utf16(super::field_text(window, id, &mut buffer))
        .ok()
        .and_then(|text| text.parse().ok())
        .filter(|value| (min..=max).contains(value))
        .ok_or_else(|| super::invalid(format!("{label} must be between {min} and {max}.")))
}

fn accept(window: HWND, mut options: Options) -> io::Result<Options> {
    options.caret_width = super::choice(window, CARET, &[0, 1, 2, 3, 4, 5])?;
    options.caret_period = number(window, BLINK, 0, 65_535, "Caret blink period")? as u16;
    options.wrap_indent = super::choice(
        window,
        WRAP,
        &[WrapIndent::Fixed, WrapIndent::Aligned, WrapIndent::Indented],
    )?;
    options.current_line = super::choice(window, LINE, &CurrentLine::MODES)?;
    options.fold_markers = super::choice(window, FOLD, &FoldMarkers::STYLES)?;
    options.eol_appearance = super::choice(window, EOL, &EolAppearance::MODES)?;
    options.current_line_frame_width =
        number(window, FRAME, 1, 6, "Current line frame width")? as u8;
    options.text_padding.left = number(window, LEFT, 0, 30, "Left padding")? as u8;
    options.text_padding.right = number(window, RIGHT, 0, 30, "Right padding")? as u8;
    options.text_padding.distraction_divisor =
        number(window, DISTRACTION, 3, 9, "Distraction free divisor")? as u8;
    options.scroll_beyond_last_line = super::checked(window, 1310);
    options.virtual_space = super::checked(window, 1311);
    options.wrap_markers = super::checked(window, 1312);
    options.keep_selection_on_right_click = super::checked(window, 1313);
    options.show_line_numbers = super::checked(window, 1314);
    options.show_bookmark_margin = super::checked(window, 1315);
    options.show_indent_guides = super::checked(window, 1316);
    options.smooth_font = super::checked(window, 1317);
    options.border_edge = super::checked(window, 1318);
    options.line_copy_cut = super::checked(window, 1319);
    options.drag_selection = super::checked(window, 1320);
    options.multi_selection = super::checked(window, 1321);
    options.column_to_multi = options.multi_selection && super::checked(window, 1322);
    Ok(options)
}

unsafe extern "system" fn dialog_proc(
    window: HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    let id = i32::from(wparam as u16);
    if message == WM_CLOSE || (message == WM_COMMAND && id == IDCANCEL) {
        unsafe {
            EndDialog(window, IDCANCEL as isize);
        }
        return 1;
    }
    if message == WM_INITDIALOG {
        unsafe {
            SetWindowLongPtrW(window, GWLP_USERDATA, lparam as _);
        }
        let state = unsafe { &*(lparam as *const RefCell<Dialog>) };
        initialize(window, state.borrow().initial);
        crate::dark_mode::style_dialog(window);
        return 1;
    }
    if message != WM_COMMAND || id != IDOK {
        return 0;
    }
    let pointer = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const RefCell<Dialog>;
    let Some(state) = (unsafe { pointer.as_ref() }) else {
        return 0;
    };
    let initial = state.borrow().initial;
    match accept(window, initial) {
        Ok(options) => {
            state.borrow_mut().result = Some(options);
            unsafe {
                EndDialog(window, IDOK as isize);
            }
        }
        Err(error) => {
            let text = super::wide(&error.to_string());
            unsafe {
                crate::confirmation::message_box(
                    window,
                    text.as_ptr(),
                    w!("Editor display and selection"),
                    MB_OK | MB_ICONERROR,
                );
            }
        }
    }
    1
}

fn template(rtl: bool) -> Vec<u32> {
    use crate::dialog_layout::*;
    const FIELDS: [(i32, &str, bool); 10] = [
        (CARET, "Caret style", true),
        (BLINK, "Blink period (ms; 0 = off)", false),
        (WRAP, "Wrapped line indentation", true),
        (LINE, "Current line", true),
        (FRAME, "Current line frame (1-6)", false),
        (LEFT, "Left padding (0-30)", false),
        (RIGHT, "Right padding (0-30)", false),
        (DISTRACTION, "Distraction free divisor (3-9)", false),
        (FOLD, "Folding markers", true),
        (EOL, "End-of-line appearance", true),
    ];
    const FIELD_PITCH: u16 = FIELD_HEIGHT + GAP;
    const CHECK_PITCH: u16 = CHECK_HEIGHT + 2;
    const CHECKS_LEFT: u16 = 252;
    const WIDTH: u16 = 496;
    let fields = MARGIN + FIELDS.len() as u16 * FIELD_PITCH - GAP;
    let checks = MARGIN + CHECKS.len() as u16 * CHECK_PITCH;
    let size = [WIDTH, fields.max(checks) + SECTION + BUTTON_HEIGHT + MARGIN];
    let mut controls = Vec::new();
    for (row, (id, label, combo)) in FIELDS.into_iter().enumerate() {
        let y = MARGIN + row as u16 * FIELD_PITCH;
        controls.push((-1, [MARGIN, y + LABEL_DROP, 132, LABEL_HEIGHT], VISIBLE, STATIC, label));
        controls.push(if combo {
            (id, [144, y, 92, 100], DROP_LIST, COMBO_BOX, "")
        } else {
            (id, [144, y, 92, FIELD_HEIGHT], NUMBER_FIELD, EDIT, "")
        });
    }
    for (index, label) in CHECKS.into_iter().enumerate() {
        let y = MARGIN + 1 + index as u16 * CHECK_PITCH;
        controls.push((1310 + index as i32, [CHECKS_LEFT, y, WIDTH - MARGIN - CHECKS_LEFT, CHECK_HEIGHT], CHECK, BUTTON, label));
    }
    let buttons = command_row(size, &[BUTTON_WIDTH, BUTTON_WIDTH]);
    controls.push((IDOK, buttons[0], DEFAULT_PUSH, BUTTON, "OK"));
    controls.push((IDCANCEL, buttons[1], PUSH, BUTTON, "Cancel"));
    super::build_dialog_template("Editor display and selection", size, &controls, rtl)
}

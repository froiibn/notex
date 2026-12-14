// Rust port of how Scintilla's ScintillaBase.cxx shows call tips.
// Copyright 1998-2003 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.

use std::rc::Rc;

use super::ScintillaBase;
use crate::sci::editor::NotificationData;
use crate::sci::geometry::{trunc_i32, Point};
use crate::sci::scintilla_types::Notification;
use crate::sci::view_style::{STYLE_CALL_TIP, STYLE_DEFAULT};
use crate::sci::Position;

impl ScintillaBase {
    /// `CallTip::CallTipCancel`.
    pub fn call_tip_cancel(&self) {
        let window = self.ct_mut().call_tip_cancel();
        if let Some(window) = window {
            window.destroy();
        }
    }

    /// Shows a tip at a point of the main window. Without a main window there is nothing
    /// to measure with and no tip; the original calls a surface that is not there.
    pub fn call_tip_show(&self, pt: Point, defn: &[u8]) {
        self.ac.cancel();
        // If container knows about StyleCallTip then use it in place of the
        // StyleDefault for the face name, size and character set. Also use it
        // for the foreground and background colour.
        let use_style = self.ct().use_style_call_tip();
        let (font, line_height) = {
            let vs = self.vs();
            let style = &vs.styles[if use_style { STYLE_CALL_TIP } else { STYLE_DEFAULT }];
            if use_style {
                self.ct_mut().set_fore_back(style.fore, style.back);
            }
            (style.font.clone(), vs.line_height)
        };
        let pt = if self.w_margin.created() { pt + self.get_visible_origin_in_main() } else { pt };
        let Some(mut surface_measure) = self.create_measurement_surface() else {
            return;
        };
        let (caret, code_page) = (self.model().sel.main_caret(), self.code_page());
        let mut rc = self.ct_mut().call_tip_start(caret, pt, line_height, defn, code_page, &mut *surface_measure, font);
        // If the call-tip window would be out of the client
        // space
        let rc_client = self.get_client_rectangle();
        let offset = f64::from(line_height.wrapping_add(trunc_i32(rc.height())));
        // adjust so it displays above the text.
        if rc.bottom > rc_client.bottom && rc.height() < rc_client.height() {
            rc.top -= offset;
            rc.bottom -= offset;
        }
        // adjust so it displays below the text.
        if rc.top < rc_client.top && rc.height() < rc_client.height() {
            rc.top += offset;
            rc.bottom += offset;
        }
        // Now display the window.
        self.create_call_tip_window(rc);
        let window = Rc::clone(&self.ct().w_call_tip);
        window.set_position_relative(rc, &*self.w_main);
        window.show(true);
        window.invalidate_all();
    }

    /// Tells the application where the tip was clicked. `CallTip::mouse_click` comes first.
    pub fn call_tip_click(&self) {
        let click_place = self.ct().click_place;
        self.notify_parent(NotificationData { position: click_place as Position, ..NotificationData::new(Notification::CallTipClick) });
    }
}

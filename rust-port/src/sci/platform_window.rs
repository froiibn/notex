// Rust port of the window, list box and menu contracts in Scintilla's Platform.h that the
// completion list, the call tip and the context menu use.
// Copyright 1998-2009 by Neil Hodgson <neilh@scintilla.org>
// The License.txt file in the original Scintilla sources describes the conditions under
// which this software may be distributed.
//
// Only the abstract contract lives here; the Win32 implementations (PlatWin.cxx,
// ListBox.cxx) are in `win32`. Differences that follow from Rust:
// - The original `Window` is a value holding a handle, with the platform's functions as
//   its methods. Here it is a trait, so that a platform supplies the methods, and
//   assigning a handle is `assign`. A window is shared as `Rc<dyn Window>`.
// - Methods take `&self`: a window is a handle whose state lives in the system, and the
//   system can call back into the owner of the window while one of them runs (selecting
//   an item notifies the delegate before `select` returns).
// - Strings are `&[u8]` without their terminating NUL.
// - `cursorLast` is left out: the Win32 platform never reads it.
// - `ListBox::Append` and `ListBox::Find` are left out: nothing in Scintilla calls them
//   and the Win32 list box implements neither.

use std::rc::Weak;

use super::geometry::{ColourRGBA, PRectangle, Point};
use super::scintilla_types::{AutoCompleteOption, CursorShape, Technology};
use super::surface::{Font, WindowId};
use super::xpm::Xpm;

/// `Window::Cursor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cursor {
    Invalid,
    Text,
    Arrow,
    Up,
    Wait,
    Horizontal,
    Vertical,
    ReverseArrow,
    Hand,
}

impl Cursor {
    /// The cursor an application asks for by its number in `CursorShape`, the same as in
    /// this enumeration. Other numbers give the cursor for `Invalid`.
    pub fn from_shape(shape: CursorShape) -> Self {
        match shape.0 {
            1 => Self::Text,
            2 => Self::Arrow,
            3 => Self::Up,
            4 => Self::Wait,
            5 => Self::Horizontal,
            6 => Self::Vertical,
            7 => Self::ReverseArrow,
            8 => Self::Hand,
            _ => Self::Invalid,
        }
    }
}

/// A window. It does not own the system window, which normally lives longer.
pub trait Window {
    /// `GetID`.
    fn get_id(&self) -> WindowId;
    /// Use another system window (`operator=(WindowID)`).
    fn assign(&self, wid: WindowId);
    fn created(&self) -> bool {
        !self.get_id().is_null()
    }
    /// Destroy the system window, if there is one, and forget it.
    fn destroy(&self);
    fn get_client_position(&self) -> PRectangle;
    /// Move to a rectangle in the client coordinates of `relative_to`, kept on the screen.
    fn set_position_relative(&self, rc: PRectangle, relative_to: &dyn Window);
    fn show(&self, show: bool);
    fn invalidate_all(&self);
    fn get_position(&self) -> PRectangle;
    fn set_position(&self, rc: PRectangle);
    fn invalidate_rectangle(&self, rc: PRectangle);
    fn set_cursor(&self, curs: Cursor);
    fn get_monitor_rect(&self, pt: Point) -> PRectangle;
}

/// `ListBoxEvent::EventType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListBoxEventType {
    SelectionChange,
    DoubleClick,
}

/// What happened in a list box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListBoxEvent {
    pub event: ListBoxEventType,
}

/// Receives the events of a list box (`ScintillaBase` in the original).
pub trait IListBoxDelegate {
    fn list_notify(&self, event: ListBoxEvent);
}

/// The appearance of a list box. A colour that is not set is the system's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListOptions {
    pub fore: Option<ColourRGBA>,
    pub back: Option<ColourRGBA>,
    pub fore_selected: Option<ColourRGBA>,
    pub back_selected: Option<ColourRGBA>,
    pub options: AutoCompleteOption,
    pub image_scale: f32,
}

impl Default for ListOptions {
    fn default() -> Self {
        Self { fore: None, back: None, fore_selected: None, back_selected: None, options: AutoCompleteOption::Normal, image_scale: 1.0 }
    }
}

/// A popup list of words, each with an optional image.
pub trait ListBox: Window {
    fn set_font(&self, font: Option<&dyn Font>);
    fn create(&self, parent: &dyn Window, ctrl_id: i32, location: Point, line_height: i32, unicode_mode: bool, technology: Technology);
    fn set_average_char_width(&self, width: i32);
    fn set_visible_rows(&self, rows: i32);
    fn get_visible_rows(&self) -> i32;
    fn get_desired_rect(&self) -> PRectangle;
    fn caret_from_edge(&self) -> i32;
    fn clear(&self);
    /// The number of items.
    fn length(&self) -> i32;
    /// Select an item, or none for -1.
    fn select(&self, n: i32);
    /// The selected item, or -1.
    fn get_selection(&self) -> i32;
    /// The text of an item without its type; empty when there is no such item.
    fn get_value(&self, n: i32) -> Vec<u8>;
    /// The owner reads the image, as an application may pass it in either of two forms.
    fn register_image(&self, image_type: i32, image: &Xpm);
    /// `pixels_image` holds `width * height` RGBA pixels.
    fn register_rgba_image(&self, image_type: i32, width: i32, height: i32, pixels_image: &[u8]);
    fn clear_registered_images(&self);
    /// The delegate normally owns the list box, so the list box refers to it weakly.
    fn set_delegate(&self, delegate: Option<Weak<dyn IListBoxDelegate>>);
    /// Replace the items by those of `list`: words separated by `separator`, each with an
    /// image number after `typesep` if it has one.
    fn set_list(&self, list: &[u8], separator: u8, typesep: u8);
    fn set_options(&self, options: ListOptions);
}

/// The context menu (`Menu`). `ScintillaBase` has it filled through its host, which made
/// the menu and knows what it is.
pub trait PopUpMenu {
    /// `CreatePopUp`: a new, empty menu in place of the one there may be.
    fn create_pop_up(&self);
    fn destroy(&self);
    /// Show the menu at a point of the screen until the user is done with it, then
    /// destroy it. The choice arrives at the window `w` later, as a command.
    fn show(&self, pt: Point, w: &dyn Window);
}

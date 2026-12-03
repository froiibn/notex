use std::io;
use std::path::Path;

use crate::shortcuts_xml::{self, Element};

// The profile refers to both the legacy command ID and its position, including separators.
const STANDARD: [u16; 41] = [
    41001, 41002, 41006, 41007, 41003, 41004, 41010, 0, 42001, 42002, 42005, 0, 42003, 42004, 0,
    43001, 43003, 0, 44023, 44024, 0, 44035, 44036, 0, 44022, 44019, 44020, 0, 46250, 44080, 44070,
    44084, 44085, 0, 44097, 0, 42018, 42019, 42021, 42032, 42025,
];

pub struct Visibility {
    standard_hidden: [bool; STANDARD.len()],
    all_plugin_hidden: bool,
    plugin_hidden: Vec<bool>,
}

impl Default for Visibility {
    fn default() -> Self {
        Self {
            standard_hidden: [false; STANDARD.len()],
            all_plugin_hidden: false,
            plugin_hidden: Vec::new(),
        }
    }
}

impl Visibility {
    pub fn load(profile: &Path) -> io::Result<Self> {
        shortcuts_xml::read_profile(profile, "toolbarButtonsConf.xml", Self::parse)
    }

    fn parse(root: &Element<'_>) -> io::Result<Self> {
        let mut visibility = Self::default();
        let Some(toolbar) = root.children("ToolbarButtons").next() else {
            return Ok(visibility);
        };
        if let Some(standard) = toolbar.children("Standard").next() {
            if standard.attribute("hideAll")?.as_deref() == Some("yes") {
                visibility.standard_hidden.fill(true);
            } else {
                for button in standard.children("Button") {
                    if let (Some(index), Some(id)) = (
                        button.number::<usize>("index")?,
                        button.number::<u16>("id")?,
                    ) && STANDARD.get(index) == Some(&id)
                        && button.attribute("hide")?.as_deref() == Some("yes")
                    {
                        visibility.standard_hidden[index] = true;
                    }
                }
            }
        }
        if let Some(plugin) = toolbar.children("Plugin").next() {
            visibility.all_plugin_hidden = plugin.attribute("hideAll")?.as_deref() == Some("yes");
            if !visibility.all_plugin_hidden {
                for button in plugin.children("Button") {
                    visibility
                        .plugin_hidden
                        .push(button.attribute("hide")?.as_deref() == Some("yes"));
                }
            }
        }
        Ok(visibility)
    }

    pub fn standard_hidden(&self, index: usize) -> bool {
        self.standard_hidden.get(index).copied().unwrap_or(false)
    }

    pub fn plugin_hidden(&self, index: usize) -> bool {
        self.all_plugin_hidden || self.plugin_hidden.get(index).copied().unwrap_or(false)
    }
}

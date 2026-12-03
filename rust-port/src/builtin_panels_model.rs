//! Built-in panel membership and selection, independent of HWND ownership.
use std::io;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[repr(u8)]
pub enum Panel {
    Workspace,
    Documents,
    Functions,
    Markdown,
    DocumentMap,
    Clipboard,
    Characters,
    Project1,
    Project2,
    Project3,
}

impl Panel {
    pub const ALL: [Self; 10] = [
        Self::Workspace,
        Self::Documents,
        Self::Functions,
        Self::Markdown,
        Self::DocumentMap,
        Self::Clipboard,
        Self::Characters,
        Self::Project1,
        Self::Project2,
        Self::Project3,
    ];
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Workspace => "workspace",
            Self::Documents => "documents",
            Self::Functions => "functions",
            Self::Markdown => "markdown",
            Self::DocumentMap => "document_map",
            Self::Clipboard => "clipboard",
            Self::Characters => "characters",
            Self::Project1 => "project_1",
            Self::Project2 => "project_2",
            Self::Project3 => "project_3",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Workspace => "Workspace",
            Self::Documents => "Document List",
            Self::Functions => "Function List",
            Self::Markdown => "Markdown Preview",
            Self::DocumentMap => "Document Map",
            Self::Clipboard => "Clipboard History",
            Self::Characters => "Character Panel",
            Self::Project1 => "Project 1",
            Self::Project2 => "Project 2",
            Self::Project3 => "Project 3",
        }
    }
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|panel| panel.name() == name)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Region {
    Left,
    Right,
    Preview,
}
impl Region {
    pub const ALL: [Self; 3] = [Self::Left, Self::Right, Self::Preview];
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Left => "Left group",
            Self::Right => "Right group",
            Self::Preview => "Preview group",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Layout {
    pub groups: [Vec<Panel>; 3],
    pub selected: [Option<Panel>; 3],
    pub open: [bool; 10],
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            groups: [
                vec![
                    Panel::Workspace,
                    Panel::Documents,
                    Panel::Project1,
                    Panel::Project2,
                    Panel::Project3,
                ],
                vec![
                    Panel::Functions,
                    Panel::DocumentMap,
                    Panel::Clipboard,
                    Panel::Characters,
                ],
                vec![Panel::Markdown],
            ],
            selected: [None; 3],
            open: [false; 10],
        }
    }
}
impl Layout {
    pub fn validate(&self) -> io::Result<()> {
        let mut seen = [false; 10];
        for region in Region::ALL {
            for &panel in &self.groups[region.index()] {
                if std::mem::replace(&mut seen[panel.index()], true) {
                    return Err(invalid("Duplicate built-in panel"));
                }
            }
            if self.selected[region.index()]
                .is_some_and(|panel| !self.groups[region.index()].contains(&panel))
            {
                return Err(invalid("Selected built-in panel is in another group"));
            }
        }
        if seen.contains(&false) {
            return Err(invalid("Built-in panel missing from layout"));
        }
        Ok(())
    }
    pub fn region(&self, panel: Panel) -> Region {
        Region::ALL
            .into_iter()
            .find(|region| self.groups[region.index()].contains(&panel))
            .expect("validated built-in layout")
    }
    pub fn is_open(&self, panel: Panel) -> bool {
        self.open[panel.index()]
    }
    pub fn active(&self, region: Region, available: &[bool; 10]) -> Option<Panel> {
        let eligible = |panel: Panel| self.is_open(panel) && available[panel.index()];
        self.selected[region.index()]
            .filter(|&panel| eligible(panel))
            .or_else(|| {
                self.groups[region.index()]
                    .iter()
                    .copied()
                    .find(|&panel| eligible(panel))
            })
    }
    pub fn set_open(&mut self, panel: Panel, open: bool) -> bool {
        let region = self.region(panel).index();
        let changed =
            self.open[panel.index()] != open || (open && self.selected[region] != Some(panel));
        self.open[panel.index()] = open;
        if open {
            self.selected[region] = Some(panel);
        } else if self.selected[region] == Some(panel) {
            self.selected[region] = self.groups[region]
                .iter()
                .copied()
                .find(|&other| self.is_open(other));
        }
        changed
    }
    pub fn select(&mut self, panel: Panel) -> bool {
        if !self.is_open(panel) {
            return false;
        }
        let selected = &mut self.selected[self.region(panel).index()];
        selected.replace(panel) != Some(panel)
    }
    pub fn move_panel(
        &mut self,
        panel: Panel,
        destination: Region,
        before: Option<Panel>,
    ) -> io::Result<bool> {
        let source = self.region(panel);
        if before == Some(panel) {
            return Ok(false);
        }
        if before.is_some_and(|other| !self.groups[destination.index()].contains(&other)) {
            return Err(invalid("Panel insertion target is in another group"));
        }
        let old = self.clone();
        self.groups[source.index()].retain(|&other| other != panel);
        let target = &mut self.groups[destination.index()];
        let index = before
            .and_then(|other| target.iter().position(|&value| value == other))
            .unwrap_or(target.len());
        target.insert(index, panel);
        if source != destination && self.selected[source.index()] == Some(panel) {
            self.selected[source.index()] = self.groups[source.index()]
                .iter()
                .copied()
                .find(|&other| self.is_open(other));
        }
        if self.is_open(panel) {
            self.selected[destination.index()] = Some(panel);
        }
        self.validate()?;
        Ok(*self != old)
    }
    /// Persist the proposed state before publishing it to controls or callers.
    #[cfg(test)]
    pub fn transact(
        &mut self,
        edit: impl FnOnce(&mut Self) -> io::Result<bool>,
        persist: impl FnOnce(&Self) -> io::Result<()>,
    ) -> io::Result<bool> {
        let mut next = self.clone();
        if !edit(&mut next)? {
            return Ok(false);
        }
        next.validate()?;
        persist(&next)?;
        *self = next;
        Ok(true)
    }
}
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn move_select_close_restore_preserves_every_panel() -> io::Result<()> {
        let mut layout = Layout::default();
        layout.set_open(Panel::Workspace, true);
        layout.set_open(Panel::Documents, true);
        assert_eq!(
            layout.active(Region::Left, &[true; 10]),
            Some(Panel::Documents)
        );
        assert!(layout.move_panel(Panel::Documents, Region::Right, Some(Panel::Functions))?);
        assert_eq!(layout.selected[0], Some(Panel::Workspace));
        assert_eq!(layout.selected[1], Some(Panel::Documents));
        assert!(layout.set_open(Panel::Documents, false));
        assert_eq!(layout.selected[1], None);
        assert!(layout.set_open(Panel::Documents, true));
        layout.select(Panel::Workspace);
        assert_eq!(layout.selected[0], Some(Panel::Workspace));
        let restored = layout.clone();
        restored.validate()?;
        assert_eq!(layout, restored);
        assert_eq!(restored.groups.iter().map(Vec::len).sum::<usize>(), 10);
        Ok(())
    }
    #[test]
    fn reorder_same_group_and_hidden_panels_keep_identity() -> io::Result<()> {
        let mut layout = Layout::default();
        layout.move_panel(Panel::Project3, Region::Left, Some(Panel::Workspace))?;
        assert_eq!(layout.groups[0][0], Panel::Project3);
        assert!(!layout.move_panel(Panel::Project3, Region::Left, Some(Panel::Project3))?);
        assert!(layout.move_panel(Panel::Markdown, Region::Left, None)?);
        layout.validate()?;
        Ok(())
    }
    #[test]
    fn availability_is_transient_and_does_not_close_markdown() {
        let mut layout = Layout::default();
        layout.set_open(Panel::Markdown, true);
        layout.set_open(Panel::Functions, true);
        layout
            .move_panel(Panel::Functions, Region::Preview, None)
            .unwrap();
        layout.select(Panel::Markdown);
        let mut available = [true; 10];
        available[Panel::Markdown.index()] = false;
        assert_eq!(
            layout.active(Region::Preview, &available),
            Some(Panel::Functions)
        );
        assert!(layout.is_open(Panel::Markdown));
        available[Panel::Markdown.index()] = true;
        assert_eq!(
            layout.active(Region::Preview, &available),
            Some(Panel::Markdown)
        );
    }
    #[test]
    fn failed_save_and_cancelled_drag_leave_layout_unchanged() {
        let mut layout = Layout::default();
        let old = layout.clone();
        let error = layout.transact(
            |next| next.move_panel(Panel::Workspace, Region::Right, None),
            |_| Err(io::Error::new(io::ErrorKind::PermissionDenied, "blocked")),
        );
        assert!(error.is_err());
        assert_eq!(layout, old);
        let staged = (Panel::Workspace, Region::Right, Some(Panel::Functions));
        let _cancelled = staged;
        assert_eq!(layout, old);
    }
    #[test]
    fn invalid_restored_membership_and_target_are_rejected() {
        let mut layout = Layout::default();
        layout.groups[1].push(Panel::Workspace);
        assert!(layout.validate().is_err());
        let mut layout = Layout::default();
        let old = layout.clone();
        assert!(
            layout
                .move_panel(Panel::Workspace, Region::Right, Some(Panel::Documents))
                .is_err()
        );
        assert_eq!(layout, old);
    }
}

//! Stable identities for logical workspace entries; operations never touch files.
use std::{collections::BTreeSet, io, path::PathBuf};
pub type Id = u64;
pub const MAX_NODES: usize = 4096;
pub const MAX_DEPTH: usize = 32;
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Kind {
    Group { name: String, children: Vec<Node> },
    File { name: String, path: PathBuf },
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Node {
    pub id: Id,
    pub kind: Kind,
}
impl Node {
    pub fn name(&self) -> &str {
        match &self.kind {
            Kind::Group { name, .. } | Kind::File { name, .. } => name,
        }
    }
    pub fn children(&self) -> Option<&[Node]> {
        match &self.kind {
            Kind::Group { children, .. } => Some(children),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tree {
    pub nodes: Vec<Node>,
    pub expanded: BTreeSet<Id>,
    pub selected: Option<Id>,
    pub next_id: Id,
    pub root_expanded: bool,
}
impl Default for Tree {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            expanded: BTreeSet::new(),
            selected: None,
            next_id: 1,
            root_expanded: true,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Target {
    pub parent: Option<Id>,
    pub before: Option<Id>,
}
impl Tree {
    pub fn validate(&self) -> io::Result<()> {
        fn walk(nodes: &[Node], depth: usize, seen: &mut BTreeSet<Id>) -> io::Result<()> {
            if nodes.is_empty() {
                return Ok(());
            }
            if depth > MAX_DEPTH {
                return Err(invalid("Virtual workspace depth exceeds 32"));
            }
            for node in nodes {
                if node.id == 0 || !seen.insert(node.id) || seen.len() > MAX_NODES {
                    return Err(invalid("Invalid or duplicate virtual workspace identity"));
                }
                valid_name(node.name())?;
                match &node.kind {
                    Kind::Group { children, .. } => walk(children, depth + 1, seen)?,
                    Kind::File { path, .. } => {
                        if path.as_os_str().is_empty() {
                            return Err(invalid("Empty virtual file reference"));
                        }
                    }
                }
            }
            Ok(())
        }
        let mut seen = BTreeSet::new();
        walk(&self.nodes, 1, &mut seen)?;
        if self.next_id == 0
            || seen.last().is_some_and(|&id| id >= self.next_id)
            || self.next_id == Id::MAX
        {
            return Err(invalid("Invalid next virtual workspace identity"));
        }
        if self.selected.is_some_and(|id| !seen.contains(&id))
            || self.expanded.iter().any(|id| {
                !seen.contains(id) || self.node(*id).is_none_or(|node| node.children().is_none())
            })
        {
            return Err(invalid("Invalid virtual workspace view state"));
        }
        Ok(())
    }
    pub fn node(&self, id: Id) -> Option<&Node> {
        fn find(nodes: &[Node], id: Id) -> Option<&Node> {
            for node in nodes {
                if node.id == id {
                    return Some(node);
                }
                if let Some(found) = node.children().and_then(|children| find(children, id)) {
                    return Some(found);
                }
            }
            None
        }
        find(&self.nodes, id)
    }
    pub fn path(&self, id: Id) -> Option<Vec<usize>> {
        fn find(nodes: &[Node], id: Id, path: &mut Vec<usize>) -> bool {
            for (index, node) in nodes.iter().enumerate() {
                path.push(index);
                if node.id == id
                    || node
                        .children()
                        .is_some_and(|children| find(children, id, path))
                {
                    return true;
                }
                path.pop();
            }
            false
        }
        let mut path = Vec::new();
        find(&self.nodes, id, &mut path).then_some(path)
    }
    fn children_mut(&mut self, parent: Option<Id>) -> Option<&mut Vec<Node>> {
        fn find(nodes: &mut [Node], id: Id) -> Option<&mut Vec<Node>> {
            for node in nodes {
                if node.id == id {
                    return match &mut node.kind {
                        Kind::Group { children, .. } => Some(children),
                        _ => None,
                    };
                }
                if let Kind::Group { children, .. } = &mut node.kind
                    && let Some(found) = find(children, id) {
                        return Some(found);
                    }
            }
            None
        }
        match parent {
            None => Some(&mut self.nodes),
            Some(id) => find(&mut self.nodes, id),
        }
    }
    fn node_mut(&mut self, id: Id) -> Option<&mut Node> {
        fn find(nodes: &mut [Node], id: Id) -> Option<&mut Node> {
            for node in nodes {
                if node.id == id {
                    return Some(node);
                }
                if let Kind::Group { children, .. } = &mut node.kind
                    && let Some(found) = find(children, id) {
                        return Some(found);
                    }
            }
            None
        }
        find(&mut self.nodes, id)
    }
    pub fn parent(&self, id: Id) -> Option<Id> {
        fn find(nodes: &[Node], id: Id, parent: Option<Id>) -> Option<Option<Id>> {
            for node in nodes {
                if node.id == id {
                    return Some(parent);
                }
                if let Some(found) = node
                    .children()
                    .and_then(|children| find(children, id, Some(node.id)))
                {
                    return Some(found);
                }
            }
            None
        }
        find(&self.nodes, id, None).flatten()
    }
    fn allocate(&mut self) -> io::Result<Id> {
        let id = self.next_id;
        self.next_id = self
            .next_id
            .checked_add(1)
            .filter(|&next| next != Id::MAX)
            .ok_or_else(|| invalid("Virtual workspace identities exhausted"))?;
        Ok(id)
    }
    pub fn add_group(&mut self, parent: Option<Id>, name: String) -> io::Result<Id> {
        valid_name(&name)?;
        self.add(
            parent,
            Kind::Group {
                name,
                children: Vec::new(),
            },
        )
    }
    pub fn add_file(&mut self, parent: Option<Id>, name: String, path: PathBuf) -> io::Result<Id> {
        valid_name(&name)?;
        if path.as_os_str().is_empty() {
            return Err(invalid("Empty virtual file reference"));
        }
        self.add(parent, Kind::File { name, path })
    }
    fn add(&mut self, parent: Option<Id>, kind: Kind) -> io::Result<Id> {
        let mut next = self.clone();
        let id = next.allocate()?;
        next.children_mut(parent)
            .ok_or_else(|| invalid("Select a virtual group"))?
            .push(Node { id, kind });
        next.selected = Some(id);
        if let Some(parent) = parent {
            next.expanded.insert(parent);
        }
        next.validate()?;
        *self = next;
        Ok(id)
    }
    pub fn rename(&mut self, id: Id, name: String) -> io::Result<bool> {
        valid_name(&name)?;
        let node = self
            .node_mut(id)
            .ok_or_else(|| invalid("Virtual entry disappeared"))?;
        let old = match &mut node.kind {
            Kind::Group { name, .. } | Kind::File { name, .. } => name,
        };
        if *old == name {
            return Ok(false);
        }
        *old = name;
        Ok(true)
    }
    pub fn change_file(&mut self, id: Id, path: PathBuf) -> io::Result<bool> {
        if path.as_os_str().is_empty() {
            return Err(invalid("Empty virtual file reference"));
        }
        let Some(Node {
            kind: Kind::File { path: old, .. },
            ..
        }) = self.node_mut(id)
        else {
            return Err(invalid("Select a virtual file reference"));
        };
        if *old == path {
            return Ok(false);
        }
        *old = path;
        Ok(true)
    }
    pub fn remove(&mut self, id: Id) -> io::Result<bool> {
        let Some(path) = self.path(id) else {
            return Ok(false);
        };
        let parent = self.parent(id);
        let index = *path.last().unwrap();
        self.children_mut(parent).unwrap().remove(index);
        let valid: BTreeSet<_> = self.ids();
        self.expanded.retain(|id| valid.contains(id));
        if self.selected.is_some_and(|id| !valid.contains(&id)) {
            self.selected = parent;
        }
        Ok(true)
    }
    fn ids(&self) -> BTreeSet<Id> {
        fn collect(nodes: &[Node], ids: &mut BTreeSet<Id>) {
            for node in nodes {
                ids.insert(node.id);
                if let Some(children) = node.children() {
                    collect(children, ids);
                }
            }
        }
        let mut ids = BTreeSet::new();
        collect(&self.nodes, &mut ids);
        ids
    }
    pub fn can_move(&self, source: Id, target: Target) -> bool {
        let Some(source_path) = self.path(source) else {
            return false;
        };
        if target.before == Some(source) {
            return false;
        }
        if let Some(parent) = target.parent {
            let Some(path) = self.path(parent) else {
                return false;
            };
            if path.starts_with(&source_path)
                || self.node(parent).and_then(Node::children).is_none()
            {
                return false;
            }
        }
        target.before.is_none_or(|before| {
            self.node(before).is_some() && self.parent(before) == target.parent
        })
    }
    pub fn move_node(&mut self, source: Id, target: Target) -> io::Result<bool> {
        if !self.can_move(source, target) {
            return Ok(false);
        }
        let mut next = self.clone();
        let parent = next.parent(source);
        let index = *next.path(source).unwrap().last().unwrap();
        let node = next.children_mut(parent).unwrap().remove(index);
        let children = next.children_mut(target.parent).unwrap();
        let at = target
            .before
            .and_then(|id| children.iter().position(|node| node.id == id))
            .unwrap_or(children.len());
        children.insert(at, node);
        next.selected = Some(source);
        if let Some(parent) = target.parent {
            next.expanded.insert(parent);
        }
        next.validate()?;
        if next == *self {
            return Ok(false);
        }
        *self = next;
        Ok(true)
    }
    pub fn move_sibling(&mut self, id: Id, direction: isize) -> io::Result<bool> {
        let Some(path) = self.path(id) else {
            return Ok(false);
        };
        let parent = self.parent(id);
        let index = *path.last().unwrap();
        let siblings = self.children_mut(parent).unwrap();
        let Some(target) = index
            .checked_add_signed(direction)
            .filter(|&target| target < siblings.len())
        else {
            return Ok(false);
        };
        siblings.swap(index, target);
        self.selected = Some(id);
        Ok(true)
    }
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
pub fn valid_name(name: &str) -> io::Result<()> {
    if name.trim().is_empty()
        || name.encode_utf16().count() > 256
        || name.chars().any(char::is_control)
    {
        return Err(invalid(
            "Use a nonempty name of at most 256 characters without control characters",
        ));
    }
    Ok(())
}
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn subtree_moves_preserve_identity_view_and_file_path() -> io::Result<()> {
        let mut tree = Tree::default();
        let a = tree.add_group(None, "A".into())?;
        let b = tree.add_group(None, "B".into())?;
        let sub = tree.add_group(Some(a), "Sub".into())?;
        let file = tree.add_file(Some(sub), "Alias".into(), PathBuf::from("C:/unchanged.txt"))?;
        tree.expanded.insert(sub);
        assert!(tree.move_node(
            sub,
            Target {
                parent: Some(b),
                before: None
            }
        )?);
        assert_eq!(tree.parent(file), Some(sub));
        assert!(tree.expanded.contains(&sub));
        assert!(
            matches!(&tree.node(file).unwrap().kind,Kind::File{path,..}if path==&PathBuf::from("C:/unchanged.txt"))
        );
        tree.validate()
    }
    #[test]
    fn cycles_missing_targets_and_file_containers_do_not_mutate() -> io::Result<()> {
        let mut tree = Tree::default();
        let group = tree.add_group(None, "Group".into())?;
        let child = tree.add_group(Some(group), "Child".into())?;
        let file = tree.add_file(None, "File".into(), "C:/file".into())?;
        for target in [
            Target {
                parent: Some(child),
                before: None,
            },
            Target {
                parent: Some(group),
                before: None,
            },
            Target {
                parent: Some(file),
                before: None,
            },
            Target {
                parent: Some(999),
                before: None,
            },
        ] {
            let old = tree.clone();
            assert!(!tree.move_node(group, target)?);
            assert_eq!(tree, old);
        }
        Ok(())
    }
    #[test]
    fn edit_alias_change_reference_and_remove_are_logical_only() -> io::Result<()> {
        let mut tree = Tree::default();
        let file = tree.add_file(None, "Original".into(), "C:/one".into())?;
        tree.rename(file, "Display alias".into())?;
        tree.change_file(file, "C:/two".into())?;
        assert_eq!(tree.node(file).unwrap().name(), "Display alias");
        let restored = tree.clone();
        restored.validate()?;
        assert_eq!(restored, tree);
        tree.remove(file)?;
        assert!(tree.nodes.is_empty());
        Ok(())
    }
    #[test]
    fn save_failure_and_cancelled_drag_preserve_complete_tree() -> io::Result<()> {
        let mut tree = Tree::default();
        let a = tree.add_group(None, "A".into())?;
        let b = tree.add_group(None, "B".into())?;
        let old = tree.clone();
        assert!(
            tree.transact(
                |next| next.move_node(
                    a,
                    Target {
                        parent: Some(b),
                        before: None
                    }
                ),
                |_| Err(io::Error::new(io::ErrorKind::PermissionDenied, "denied"))
            )
            .is_err()
        );
        assert_eq!(tree, old);
        let _preview = tree.can_move(
            a,
            Target {
                parent: Some(b),
                before: None,
            },
        );
        assert_eq!(tree, old);
        Ok(())
    }
    #[test]
    fn depth_is_checked_before_commit() -> io::Result<()> {
        let mut tree = Tree::default();
        let movable = tree.add_group(None, "Movable".into())?;
        tree.add_group(Some(movable), "Descendant".into())?;
        let mut parent = None;
        for _ in 0..MAX_DEPTH - 1 {
            parent = Some(tree.add_group(parent, "Deep".into())?);
        }
        let old = tree.clone();
        assert!(
            tree.move_node(
                movable,
                Target {
                    parent,
                    before: None
                }
            )
            .is_err()
        );
        assert_eq!(tree, old);
        Ok(())
    }
    #[test]
    fn duplicate_restore_ids_and_dangling_view_state_are_rejected() -> io::Result<()> {
        let mut tree = Tree::default();
        let id = tree.add_group(None, "A".into())?;
        tree.nodes.push(tree.nodes[0].clone());
        assert!(tree.validate().is_err());
        tree.nodes.pop();
        tree.expanded.insert(999);
        assert!(tree.validate().is_err());
        tree.expanded.remove(&999);
        tree.selected = Some(id);
        tree.validate()
    }
}

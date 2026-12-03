//! Versioned sidecar encoding for logical entries, including lossless Windows paths.
use crate::workspace_virtual_model::{Kind, MAX_DEPTH, Node, Tree};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    ffi::OsString,
    io,
    os::windows::ffi::{OsStrExt, OsStringExt},
};
pub fn encode(tree: &Tree) -> io::Result<Vec<u8>> {
    fn node(value: &Node) -> Value {
        match &value.kind {
            Kind::Group { name, children } => {
                json!({"id":value.id,"kind":"group","name":name,"children":children.iter().map(node).collect::<Vec<_>>()})
            }
            Kind::File { name, path } => {
                json!({"id":value.id,"kind":"file","name":name,"path_utf16":path.as_os_str().encode_wide().collect::<Vec<_>>()})
            }
        }
    }
    serde_json::to_vec(&json!({"version":1,"next_id":tree.next_id,"nodes":tree.nodes.iter().map(node).collect::<Vec<_>>(),"expanded":tree.expanded,"selected":tree.selected,"root_expanded":tree.root_expanded})).map_err(io::Error::other)
}
pub fn decode(bytes: &[u8]) -> io::Result<Tree> {
    fn nodes(values: &Value, depth: usize, count: &mut usize) -> io::Result<Vec<Node>> {
        let values = values
            .as_array()
            .ok_or_else(|| invalid("Invalid virtual workspace children"))?;
        if !values.is_empty() && depth > MAX_DEPTH {
            return Err(invalid("Virtual workspace nesting exceeds 32"));
        }
        let mut output = Vec::new();
        for value in values {
            *count += 1;
            if *count > crate::workspace_virtual_model::MAX_NODES {
                return Err(invalid("Virtual workspace exceeds 4096 entries"));
            }
            let id = value["id"]
                .as_u64()
                .ok_or_else(|| invalid("Invalid virtual workspace identity"))?;
            let name = value["name"]
                .as_str()
                .ok_or_else(|| invalid("Invalid virtual workspace name"))?
                .to_owned();
            let kind = match value["kind"].as_str() {
                Some("group") => Kind::Group {
                    name,
                    children: nodes(&value["children"], depth + 1, count)?,
                },
                Some("file") => {
                    let units = value["path_utf16"]
                        .as_array()
                        .filter(|units| !units.is_empty() && units.len() <= 32767)
                        .ok_or_else(|| invalid("Invalid virtual file path"))?;
                    let units = units
                        .iter()
                        .map(|unit| {
                            unit.as_u64()
                                .and_then(|unit| u16::try_from(unit).ok())
                                .filter(|&unit| unit != 0)
                                .ok_or_else(|| invalid("Invalid virtual file path"))
                        })
                        .collect::<io::Result<Vec<_>>>()?;
                    Kind::File {
                        name,
                        path: OsString::from_wide(&units).into(),
                    }
                }
                _ => return Err(invalid("Unknown virtual workspace entry kind")),
            };
            output.push(Node { id, kind });
        }
        Ok(output)
    }
    let value: Value = serde_json::from_slice(bytes).map_err(io::Error::other)?;
    if value["version"].as_u64() != Some(1) {
        return Err(invalid("Unsupported virtual workspace version"));
    }
    let nodes = nodes(&value["nodes"], 1, &mut 0)?;
    let next_id = value["next_id"]
        .as_u64()
        .ok_or_else(|| invalid("Invalid next virtual identity"))?;
    let mut expanded = BTreeSet::new();
    for value in value["expanded"]
        .as_array()
        .ok_or_else(|| invalid("Invalid virtual expansion state"))?
    {
        let id = value
            .as_u64()
            .ok_or_else(|| invalid("Invalid virtual expansion identity"))?;
        if !expanded.insert(id) {
            return Err(invalid("Duplicate virtual expansion identity"));
        }
    }
    let selected = if value["selected"].is_null() {
        None
    } else {
        Some(
            value["selected"]
                .as_u64()
                .ok_or_else(|| invalid("Invalid selected virtual identity"))?,
        )
    };
    let tree = Tree {
        nodes,
        expanded,
        selected,
        next_id,
        root_expanded: value["root_expanded"]
            .as_bool()
            .ok_or_else(|| invalid("Invalid virtual root expansion state"))?,
    };
    tree.validate()?;
    Ok(tree)
}
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persisted_aliases_subtrees_selection_and_utf16_paths_round_trip() -> io::Result<()> {
        let mut tree = Tree::default();
        let group = tree.add_group(None, "한글 group".into())?;
        let path = OsString::from_wide(&[67, 58, 92, 0xd800, 46, 116, 120, 116]);
        tree.add_file(Some(group), "Logical alias".into(), path.into())?;
        tree.expanded.insert(group);
        assert_eq!(decode(&encode(&tree)?)?, tree);
        Ok(())
    }
    #[test]
    fn invalid_versions_duplicate_ids_and_nul_paths_are_rejected() -> io::Result<()> {
        assert!(decode(br#"{"version":9}"#).is_err());
        let mut tree = Tree::default();
        tree.add_file(None, "file".into(), "C:/file".into())?;
        let mut value: Value = serde_json::from_slice(&encode(&tree)?).unwrap();
        value["nodes"][0]["path_utf16"] = json!([67, 0]);
        assert!(decode(&serde_json::to_vec(&value).unwrap()).is_err());
        Ok(())
    }
}

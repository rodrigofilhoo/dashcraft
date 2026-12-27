//! Bookmarks: PBIR `definition/bookmarks/` and the legacy `config.bookmarks`
//! of a PBIX `Layout`, read into [`pbi_model::Bookmark`]s in pane order.
//!
//! The source files stay verbatim in [`crate::PbirReport::files`]; this only
//! reads them.

use indexmap::IndexMap;
use pbi_model::{Bookmark, Origin};
use serde_json::{Map as JsonMap, Value, json};

use crate::convert::Ctx;
use crate::error::{PbirError, codes};
use crate::json::JsonStyle;
use crate::reader::PbirFile;

/// Folder of the bookmark files.
pub const BOOKMARKS_DIR: &str = "definition/bookmarks/";
/// Order and groups of the Bookmarks pane.
pub const BOOKMARKS_JSON: &str = "definition/bookmarks/bookmarks.json";
const BOOKMARK_SUFFIX: &str = ".bookmark.json";
/// `$schema` for `definition/bookmarks/bookmarks.json`.
pub const BOOKMARKS_METADATA_SCHEMA: &str = "https://developer.microsoft.com/json-schemas/fabric/item/report/definition/bookmarksMetadata/1.0.0/schema.json";
/// `$schema` for `definition/bookmarks/<name>.bookmark.json`.
pub const BOOKMARK_SCHEMA: &str = "https://developer.microsoft.com/json-schemas/fabric/item/report/definition/bookmark/2.1.0/schema.json";

/// Path of a bookmark file inside a PBIR report folder.
pub fn bookmark_path(name: &str) -> String {
    format!("{BOOKMARKS_DIR}{name}{BOOKMARK_SUFFIX}")
}

/// The bookmarks of a PBIR report: `bookmarks.json` order and groups, then
/// bookmark files it does not list (by file name).
pub(crate) fn pbir_bookmarks(files: &IndexMap<String, PbirFile>, ctx: &mut Ctx) -> Vec<Bookmark> {
    let mut by_name: IndexMap<String, Bookmark> = IndexMap::new();
    for (path, file) in files {
        let Some(rest) = path.strip_prefix(BOOKMARKS_DIR) else {
            continue;
        };
        if rest.contains('/') || !rest.ends_with(BOOKMARK_SUFFIX) {
            continue;
        }
        let Some(json) = parse(path, &file.bytes, ctx) else {
            continue;
        };
        let mut b = bookmark(&json);
        if b.name.is_empty() {
            b.name = rest.trim_end_matches(BOOKMARK_SUFFIX).to_owned();
        }
        by_name.insert(b.name.clone(), b);
    }
    if by_name.is_empty() && !files.contains_key(BOOKMARKS_JSON) {
        return Vec::new();
    }

    let mut out = Vec::new();
    let meta = files
        .get(BOOKMARKS_JSON)
        .and_then(|f| parse(BOOKMARKS_JSON, &f.bytes, ctx));
    for item in meta
        .as_ref()
        .and_then(|m| m.get("items"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = str_of(item, "name");
        match item.get("children").and_then(Value::as_array) {
            Some(children) => {
                let children = children
                    .iter()
                    .filter_map(|c| {
                        let child = match c {
                            Value::String(s) => s.clone(),
                            other => str_of(other, "name"),
                        };
                        take(&mut by_name, &child, ctx)
                    })
                    .collect();
                out.push(Bookmark {
                    display_name: str_of(item, "displayName"),
                    name,
                    children,
                    ..Bookmark::default()
                });
            }
            None => out.extend(take(&mut by_name, &name, ctx)),
        }
    }
    out.extend(by_name.into_values());
    out
}

/// The bookmarks of a legacy layout's `config.bookmarks` (full objects,
/// groups with nested `children`).
pub(crate) fn legacy_bookmarks(value: Option<&Value>) -> Vec<Bookmark> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|item| {
            let mut b = bookmark(item);
            b.children = item
                .get("children")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(bookmark)
                .collect();
            b
        })
        .collect()
}

fn bookmark(json: &Value) -> Bookmark {
    Bookmark {
        name: str_of(json, "name"),
        display_name: str_of(json, "displayName"),
        children: Vec::new(),
        options: json.get("options").cloned().unwrap_or(Value::Null),
        exploration_state: json.get("explorationState").cloned().unwrap_or(Value::Null),
    }
}

fn str_of(json: &Value, key: &str) -> String {
    json.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn take(by_name: &mut IndexMap<String, Bookmark>, name: &str, ctx: &mut Ctx) -> Option<Bookmark> {
    let found = by_name.shift_remove(name);
    if found.is_none() {
        ctx.warn(
            codes::MISSING_FILE,
            format!("bookmark '{name}' is listed in bookmarks.json but has no file"),
            &Origin::file(BOOKMARKS_JSON),
        );
    }
    found
}

fn parse(path: &str, bytes: &[u8], ctx: &mut Ctx) -> Option<Value> {
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match serde_json::from_slice::<Value>(text) {
        Ok(v) if v.is_object() => Some(v),
        Ok(_) => {
            ctx.warn(
                codes::INVALID_FILE,
                "a bookmark file is not a JSON object".into(),
                &Origin::file(path),
            );
            None
        }
        Err(e) => {
            ctx.warn(
                codes::INVALID_FILE,
                format!("invalid bookmark JSON: {e}"),
                &Origin::file(path),
            );
            None
        }
    }
}

/// Serializes `bookmarks.json` (`bookmarksMetadata 1.0.0`).
pub fn bookmarks_metadata_to_json(bookmarks: &[Bookmark]) -> Value {
    let items: Vec<Value> = bookmarks
        .iter()
        .map(|b| {
            let is_group = !b.children.is_empty()
                || (b.options.is_null()
                    && b.exploration_state.is_null()
                    && !b.display_name.is_empty());
            if is_group {
                let children: Vec<String> = b.children.iter().map(|c| c.name.clone()).collect();
                json!({
                    "name": b.name,
                    "displayName": b.display_name,
                    "children": children,
                })
            } else {
                json!({ "name": b.name })
            }
        })
        .collect();
    json!({
        "$schema": BOOKMARKS_METADATA_SCHEMA,
        "items": items,
    })
}

/// Serializes a single leaf [`Bookmark`] into `bookmark 2.1.0` JSON.
pub fn bookmark_to_json(b: &Bookmark) -> Value {
    let mut obj = JsonMap::new();
    obj.insert(
        "$schema".to_owned(),
        Value::String(BOOKMARK_SCHEMA.to_owned()),
    );
    obj.insert(
        "displayName".to_owned(),
        Value::String(b.display_name.clone()),
    );
    obj.insert("name".to_owned(), Value::String(b.name.clone()));
    if !b.options.is_null() {
        obj.insert("options".to_owned(), b.options.clone());
    }
    let exploration = if b.exploration_state.is_null() {
        json!({})
    } else {
        b.exploration_state.clone()
    };
    obj.insert("explorationState".to_owned(), exploration);
    Value::Object(obj)
}

/// Flattens leaf bookmarks in pane order (excluding group headers).
pub fn collect_leaf_bookmarks(bookmarks: &[Bookmark]) -> Vec<&Bookmark> {
    let mut out = Vec::new();
    for b in bookmarks {
        if !b.children.is_empty() {
            out.extend(b.children.iter());
        } else if !(b.options.is_null()
            && b.exploration_state.is_null()
            && !b.display_name.is_empty())
        {
            out.push(b);
        }
    }
    out
}

/// Patches `definition/bookmarks/` files in `files` when `before != after`,
/// keeping unmodified bookmark files byte-identical and using `JsonStyle::default()`
/// for newly created files.
pub fn patch_bookmarks_in_files(
    files: &mut IndexMap<String, PbirFile>,
    before: &[Bookmark],
    after: &[Bookmark],
) -> Result<(), PbirError> {
    if before == after {
        return Ok(());
    }
    if after.is_empty() {
        files.shift_remove(BOOKMARKS_JSON);
        files.retain(|path, _| {
            !(path.starts_with(BOOKMARKS_DIR)
                && !path[BOOKMARKS_DIR.len()..].contains('/')
                && path.ends_with(BOOKMARK_SUFFIX))
        });
        return Ok(());
    }

    let meta_style = files
        .get(BOOKMARKS_JSON)
        .map_or_else(JsonStyle::default, |f| JsonStyle::detect(&f.bytes));
    let meta_json = bookmarks_metadata_to_json(after);
    let meta_bytes = meta_style
        .to_vec(&meta_json)
        .map_err(|e| PbirError::Serialize {
            path: BOOKMARKS_JSON.to_owned(),
            message: e.to_string(),
        })?;
    files.insert(
        BOOKMARKS_JSON.to_owned(),
        PbirFile {
            bytes: meta_bytes,
            parsed: false,
        },
    );

    let before_leaves: IndexMap<&str, &Bookmark> = collect_leaf_bookmarks(before)
        .into_iter()
        .map(|b| (b.name.as_str(), b))
        .collect();
    let after_leaves = collect_leaf_bookmarks(after);
    let after_paths: std::collections::HashSet<String> = after_leaves
        .iter()
        .map(|b| bookmark_path(&b.name))
        .collect();

    files.retain(|path, _| {
        if path.starts_with(BOOKMARKS_DIR)
            && !path[BOOKMARKS_DIR.len()..].contains('/')
            && path.ends_with(BOOKMARK_SUFFIX)
        {
            after_paths.contains(path)
        } else {
            true
        }
    });

    for ab in after_leaves {
        let path = bookmark_path(&ab.name);
        if before_leaves
            .get(ab.name.as_str())
            .is_some_and(|bb| *bb == ab)
            && files.contains_key(&path)
        {
            continue;
        }
        let style = files
            .get(&path)
            .map_or_else(JsonStyle::default, |f| JsonStyle::detect(&f.bytes));
        let json = bookmark_to_json(ab);
        let bytes = style.to_vec(&json).map_err(|e| PbirError::Serialize {
            path: path.clone(),
            message: e.to_string(),
        })?;
        files.insert(
            path,
            PbirFile {
                bytes,
                parsed: false,
            },
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarks_roundtrip_and_noop_is_byte_identical() {
        let b1 = Bookmark {
            name: "bm1".into(),
            display_name: "View 1".into(),
            children: Vec::new(),
            options: json!({ "suppressData": false }),
            exploration_state: json!({ "version": "1.3", "activeSection": "p1" }),
        };
        let b2 = Bookmark {
            name: "bm2".into(),
            display_name: "View 2".into(),
            children: Vec::new(),
            options: Value::Null,
            exploration_state: json!({ "version": "1.3", "activeSection": "p2" }),
        };
        let group = Bookmark {
            name: "grp1".into(),
            display_name: "Group 1".into(),
            children: vec![b1.clone(), b2.clone()],
            options: Value::Null,
            exploration_state: Value::Null,
        };
        let list = vec![group];
        let mut files = IndexMap::new();
        patch_bookmarks_in_files(&mut files, &[], &list).unwrap();
        assert!(files.contains_key(BOOKMARKS_JSON));
        assert!(files.contains_key(&bookmark_path("bm1")));
        assert!(files.contains_key(&bookmark_path("bm2")));

        let mut ctx = Ctx::default();
        let parsed = pbir_bookmarks(&files, &mut ctx);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].display_name, "Group 1");
        assert_eq!(parsed[0].children.len(), 2);
        assert_eq!(parsed[0].children[0].name, "bm1");
        assert_eq!(parsed[0].children[1].name, "bm2");

        // No-op preserves exact bytes.
        let before_files = files.clone();
        patch_bookmarks_in_files(&mut files, &list, &list).unwrap();
        assert_eq!(
            files.get(BOOKMARKS_JSON).unwrap().bytes,
            before_files.get(BOOKMARKS_JSON).unwrap().bytes
        );
    }
}

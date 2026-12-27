//! MS-QDEFF `DataMashup` binary package decoder.
//!
//! Layout:
//! - `u32` LE version (`0`)
//! - `u32` LE package ZIP length (`pkg_len`)
//! - `pkg_len` bytes: OPC ZIP containing `Formulas/Section1.m`, `Config/Package.xml`, `[Content_Types].xml`, etc.
//! - `u32` LE `Permissions` length + bytes
//! - `u32` LE `Metadata` length + bytes
//! - optional `u32` LE `PermissionBindings` length + bytes

use std::collections::{BTreeSet, HashMap, HashSet};

use pbi_model::{Diagnostic, NamedExpression, Origin, PartitionSource, QueryGroup};
use roxmltree::{Document as XmlDocument, ParsingOptions};

use super::Builder;
use super::codes;
use super::mashup::parse_m;
use super::mashup_mechanics::{self, Container as MashupContainer};
use crate::container::{Container, ContainerError, Limits, ZipContainer, decode_text};

/// Maximum size of a single `.m` file read from `DataMashup`.
const M_MAX_BYTES: usize = 16 * 1024 * 1024;
/// Maximum size of an XML metadata/config part read from `DataMashup` or Excel `customXml`.
const XML_MAX_BYTES: usize = 4 * 1024 * 1024;

/// Decoded `Config/Package.xml` inside a `DataMashup` package.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackageXmlConfig {
    /// Package format version string (e.g. `2.157.1354.0`).
    pub version: Option<String>,
    /// Minimum compatible engine version.
    pub min_version: Option<String>,
    /// Package culture (e.g. `en-US`, `pt-BR`).
    pub culture: Option<String>,
    /// Formula part paths declared in `<Formulas><Formula>...</Formula></Formulas>`.
    pub formula_paths: Vec<String>,
}

/// One resource/privacy entry from the `Permissions` XML section.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MashupPermissionEntry {
    /// Resource kind (e.g. `File`, `Web`, `Sql`, `Folder`).
    pub resource_kind: Option<String>,
    /// Canonical resource path or URL.
    pub resource_path: Option<String>,
    /// Permission scope (if present).
    pub scope: Option<String>,
    /// Privacy level (`Public`, `Organizational`, `Private`, `None`).
    pub privacy_level: Option<String>,
}

/// Decoded `Permissions` XML section of a `DataMashup` package.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MashupPermissions {
    /// Whether the Formula Firewall is enabled in the package permissions.
    pub firewall_enabled: Option<bool>,
    /// Whether future roots can be evaluated without prompting.
    pub can_evaluate_future_roots: Option<bool>,
    /// Per-location / per-resource privacy entries.
    pub entries: Vec<MashupPermissionEntry>,
}

/// Typed value of a `StableEntries` entry in `<LocalPackageMetadataFile>` (MS-QDEFF).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetadataValue {
    /// `l`-prefixed integer or boolean (`l0` / `l1`).
    Long(i64),
    /// `s`-prefixed string.
    String(String),
    /// `d`-prefixed ISO-8601 / ticks datetime string.
    DateTime(String),
    /// `f`-prefixed floating-point string.
    Double(String),
    /// `c`-prefixed content identifier.
    ContentId(String),
    /// Unprefixed or unrecognized value.
    Raw(String),
}

impl MetadataValue {
    /// Interprets a MS-QDEFF `StableEntries` `Value` attribute using its 1-letter type prefix.
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        let mut chars = raw.chars();
        let Some(prefix) = chars.next() else {
            return Self::Raw(String::new());
        };
        let rest = chars.as_str();
        match prefix {
            'l' => rest
                .parse::<i64>()
                .map_or_else(|_| Self::Raw(raw.to_owned()), Self::Long),
            's' => Self::String(rest.to_owned()),
            'd' => Self::DateTime(rest.to_owned()),
            'f' => Self::Double(rest.to_owned()),
            'c' => Self::ContentId(rest.to_owned()),
            _ => Self::Raw(raw.to_owned()),
        }
    }

    /// Returns this value as a boolean when it is `Long(0|1)` or `"true"`/`"false"`.
    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Long(n) => Some(*n != 0),
            Self::String(s) | Self::Raw(s) => match s.trim().to_ascii_lowercase().as_str() {
                "1" | "true" => Some(true),
                "0" | "false" => Some(false),
                _ => None,
            },
            _ => None,
        }
    }

    /// Returns the string payload for string-like values.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) | Self::DateTime(s) | Self::Double(s) | Self::ContentId(s) => {
                Some(s.as_str())
            }
            Self::Raw(s) => Some(s.as_str()),
            Self::Long(_) => None,
        }
    }
}

/// One `<Entry Type="..." Value="..."/>` inside `<StableEntries>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MashupMetadataEntry {
    /// Entry key (e.g. `FillEnabled`, `LoadToReportDisabled`, `QueryGroupID`, `QueryGroups`).
    pub key: String,
    /// Decoded MS-QDEFF typed value.
    pub value: MetadataValue,
}

/// One `<Item>` inside `<LocalPackageMetadataFile><Items>`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MashupMetadataItem {
    /// `<ItemType>` (e.g. `Formula`, `AllFormulas`).
    pub item_type: String,
    /// `<ItemPath>` (e.g. `Section1/Query1`, `Section1`).
    pub item_path: String,
    /// `<StableEntries>` key-value entries.
    pub entries: Vec<MashupMetadataEntry>,
}

impl MashupMetadataItem {
    /// Looks up an entry by key.
    #[must_use]
    pub fn entry(&self, key: &str) -> Option<&MetadataValue> {
        self.entries
            .iter()
            .find(|e| e.key.eq_ignore_ascii_case(key))
            .map(|e| &e.value)
    }

    /// Looks up a boolean entry by key.
    #[must_use]
    pub fn bool_entry(&self, key: &str) -> Option<bool> {
        self.entry(key).and_then(MetadataValue::as_bool)
    }

    /// Looks up a string entry by key.
    #[must_use]
    pub fn str_entry(&self, key: &str) -> Option<&str> {
        self.entry(key).and_then(MetadataValue::as_str)
    }

    /// Extracts the query name from `item_path` (e.g. `Section1/Sales` -> `Sales`).
    #[must_use]
    pub fn query_name(&self) -> Option<&str> {
        if !self.item_type.eq_ignore_ascii_case("Formula") {
            return None;
        }
        let (_, name) = self.item_path.split_once('/')?;
        (!name.is_empty()).then_some(name)
    }
}

/// A query group definition parsed from the `QueryGroups` metadata entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MashupQueryGroup {
    /// Group GUID or identifier.
    pub id: String,
    /// Display name of the group.
    pub name: String,
    /// Optional description.
    pub description: Option<String>,
    /// Optional parent group ID for nested folders.
    pub parent_id: Option<String>,
}

/// Decoded `Metadata` section of a `DataMashup` package.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MashupMetadata {
    /// Parsed `<Item>` entries from `<LocalPackageMetadataFile>`.
    pub items: Vec<MashupMetadataItem>,
    /// Byte length of the embedded OPC content storage inside `Metadata`.
    pub content_bytes: usize,
}

impl MashupMetadata {
    /// Finds the metadata item for a formula query by name (case-insensitive).
    #[must_use]
    pub fn formula_item(&self, query_name: &str) -> Option<&MashupMetadataItem> {
        self.items.iter().find(|item| {
            item.query_name()
                .is_some_and(|q| q.eq_ignore_ascii_case(query_name))
        })
    }

    /// Extracts all query groups declared in `AllFormulas` -> `QueryGroups`.
    #[must_use]
    pub fn query_groups(&self) -> Vec<MashupQueryGroup> {
        let mut out = Vec::new();
        for item in &self.items {
            if !item.item_type.eq_ignore_ascii_case("AllFormulas") {
                continue;
            }
            let Some(raw) = item.str_entry("QueryGroups") else {
                continue;
            };
            if let Ok(serde_json::Value::Array(arr)) =
                serde_json::from_str::<serde_json::Value>(raw)
            {
                for v in arr {
                    let Some(obj) = v.as_object() else {
                        continue;
                    };
                    let id = obj
                        .get("ID")
                        .or_else(|| obj.get("Id"))
                        .or_else(|| obj.get("id"))
                        .and_then(|x| x.as_str())
                        .unwrap_or_default()
                        .to_owned();
                    let name = obj
                        .get("Name")
                        .or_else(|| obj.get("name"))
                        .and_then(|x| x.as_str())
                        .unwrap_or_default()
                        .to_owned();
                    if name.is_empty() {
                        continue;
                    }
                    let description = obj
                        .get("Description")
                        .or_else(|| obj.get("description"))
                        .and_then(|x| x.as_str())
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned);
                    let parent_id = obj
                        .get("ParentID")
                        .or_else(|| obj.get("ParentId"))
                        .or_else(|| obj.get("parentId"))
                        .and_then(|x| x.as_str())
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned);
                    out.push(MashupQueryGroup {
                        id,
                        name,
                        description,
                        parent_id,
                    });
                }
            }
        }
        out
    }
}

/// Decoded `DataMashup` (MS-QDEFF) package.
#[derive(Debug, Clone, PartialEq)]
pub struct DataMashupPackage {
    /// Normalized entry paths inside the embedded OPC ZIP.
    pub entries: Vec<String>,
    /// Extracted `.m` formula files (`Formulas/Section1.m` first when present).
    pub m_sources: Vec<DataMashupSource>,
    /// Byte length of the trailing `Permissions` section, if present.
    pub permissions_bytes: Option<usize>,
    /// Byte length of the trailing `Metadata` section, if present.
    pub metadata_bytes: Option<usize>,
    /// Byte length of the trailing `PermissionBindings` section, if present.
    pub permission_bindings_bytes: Option<usize>,
    /// Decoded `Config/Package.xml` from inside the OPC ZIP, if present and valid.
    pub package_xml: Option<PackageXmlConfig>,
    /// Decoded `Permissions` XML section, if present and valid.
    pub permissions: Option<MashupPermissions>,
    /// Decoded `Metadata` section (`<LocalPackageMetadataFile>`), if present and valid.
    pub metadata: Option<MashupMetadata>,
    /// Raw container preserving all 4 sections (including opaque `permission_bindings`) and `trailing`.
    pub raw_container: Option<MashupContainer>,
}

/// One `.m` formula file extracted from a `DataMashup` package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataMashupSource {
    /// Entry path inside the `DataMashup` ZIP (e.g. `Formulas/Section1.m`).
    pub path: String,
    /// Decoded M source text (with any leading UTF-8 BOM stripped).
    pub text: String,
}

/// Errors returned by [`parse_data_mashup`].
#[derive(Debug, thiserror::Error)]
pub enum DataMashupError {
    /// The `DataMashup` header or a trailing section is truncated.
    #[error("truncated DataMashup stream at offset {offset}")]
    Truncated { offset: usize },
    /// Unsupported `DataMashup` version (expected `0`).
    #[error("unsupported DataMashup version {version} (expected 0)")]
    UnsupportedVersion { version: u32 },
    /// The embedded ZIP package was refused by [`ZipContainer`].
    #[error("invalid DataMashup ZIP package: {0}")]
    Container(#[from] ContainerError),
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, DataMashupError> {
    let end = offset
        .checked_add(4)
        .ok_or(DataMashupError::Truncated { offset })?;
    let slice = bytes
        .get(offset..end)
        .ok_or(DataMashupError::Truncated { offset })?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_section_slice(
    bytes: &[u8],
    offset: usize,
) -> Result<Option<(&[u8], usize)>, DataMashupError> {
    if offset >= bytes.len() {
        return Ok(None);
    }
    let len = usize::try_from(read_u32_le(bytes, offset)?)
        .map_err(|_| DataMashupError::Truncated { offset })?;
    let data_start = offset
        .checked_add(4)
        .ok_or(DataMashupError::Truncated { offset })?;
    let data_end = data_start
        .checked_add(len)
        .ok_or(DataMashupError::Truncated { offset: data_start })?;
    let slice = bytes
        .get(data_start..data_end)
        .ok_or(DataMashupError::Truncated { offset: data_start })?;
    Ok(Some((slice, data_end)))
}

fn parse_xml_safe(raw: &[u8]) -> Option<XmlDocument<'_>> {
    if raw.len() > XML_MAX_BYTES {
        return None;
    }
    let text = std::str::from_utf8(raw)
        .ok()?
        .trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return None;
    }
    XmlDocument::parse_with_options(
        text,
        ParsingOptions {
            allow_dtd: false,
            ..ParsingOptions::default()
        },
    )
    .ok()
}

fn child_text<'a>(node: roxmltree::Node<'a, 'a>, name: &str) -> Option<String> {
    node.children()
        .find(|c| c.is_element() && c.tag_name().name().eq_ignore_ascii_case(name))
        .and_then(|c| c.text())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn parse_bool_str(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

/// Decodes `Config/Package.xml` from inside a `DataMashup` OPC ZIP.
#[must_use]
pub fn parse_package_xml(raw: &[u8]) -> Option<PackageXmlConfig> {
    let doc = parse_xml_safe(raw)?;
    let root = doc.root_element();
    if !root.tag_name().name().eq_ignore_ascii_case("Package") {
        return None;
    }
    let version =
        child_text(root, "Version").or_else(|| root.attribute("Version").map(str::to_owned));
    let min_version =
        child_text(root, "MinVersion").or_else(|| root.attribute("MinVersion").map(str::to_owned));
    let culture =
        child_text(root, "Culture").or_else(|| root.attribute("Culture").map(str::to_owned));
    let mut formula_paths = Vec::new();
    for node in root.descendants() {
        if node.is_element()
            && node.tag_name().name().eq_ignore_ascii_case("Formula")
            && let Some(text) = node.text().map(str::trim).filter(|s| !s.is_empty())
        {
            formula_paths.push(text.to_owned());
        }
    }
    Some(PackageXmlConfig {
        version,
        min_version,
        culture,
        formula_paths,
    })
}

/// Decodes the `Permissions` UTF-8 XML section of a `DataMashup` package.
#[must_use]
pub fn parse_permissions_xml(raw: &[u8]) -> Option<MashupPermissions> {
    let doc = parse_xml_safe(raw)?;
    let root = doc.root_element();
    let firewall_enabled = root
        .descendants()
        .find(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("Firewall"))
        .and_then(|fw| {
            child_text(fw, "Enabled").or_else(|| fw.attribute("Enabled").map(str::to_owned))
        })
        .and_then(|s| parse_bool_str(&s));
    let can_evaluate_future_roots =
        child_text(root, "CanEvaluateFutureRoots").and_then(|s| parse_bool_str(&s));

    let mut entries = Vec::new();
    for node in root.descendants() {
        if !node.is_element() {
            continue;
        }
        let tag = node.tag_name().name();
        if !tag.eq_ignore_ascii_case("Location") && !tag.eq_ignore_ascii_case("Permission") {
            continue;
        }
        let resource_kind = child_text(node, "ResourceKind")
            .or_else(|| child_text(node, "Kind"))
            .or_else(|| node.attribute("ResourceKind").map(str::to_owned));
        let resource_path = child_text(node, "ResourcePath")
            .or_else(|| child_text(node, "Path"))
            .or_else(|| child_text(node, "Key"))
            .or_else(|| node.attribute("ResourcePath").map(str::to_owned));
        let scope =
            child_text(node, "Scope").or_else(|| node.attribute("Scope").map(str::to_owned));
        let privacy_level = child_text(node, "Privacy")
            .or_else(|| child_text(node, "PrivacySetting"))
            .or_else(|| child_text(node, "PrivacyLevel"))
            .or_else(|| node.attribute("Privacy").map(str::to_owned));
        if resource_kind.is_some()
            || resource_path.is_some()
            || scope.is_some()
            || privacy_level.is_some()
        {
            entries.push(MashupPermissionEntry {
                resource_kind,
                resource_path,
                scope,
                privacy_level,
            });
        }
    }

    Some(MashupPermissions {
        firewall_enabled,
        can_evaluate_future_roots,
        entries,
    })
}

/// Decodes the `Metadata` binary section using [`mashup_mechanics::parse_metadata`]
/// and parses `<LocalPackageMetadataFile>`.
#[must_use]
pub fn parse_metadata_section(raw: &[u8]) -> Option<MashupMetadata> {
    let blob = mashup_mechanics::parse_metadata(raw).ok()?;
    let doc = parse_xml_safe(blob.xml.as_bytes())?;
    let root = doc.root_element();
    let mut items = Vec::new();
    for item_node in root
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("Item"))
    {
        let loc = item_node
            .children()
            .find(|c| c.is_element() && c.tag_name().name().eq_ignore_ascii_case("ItemLocation"));
        let item_type = loc
            .and_then(|l| child_text(l, "ItemType"))
            .unwrap_or_default();
        let item_path = loc
            .and_then(|l| child_text(l, "ItemPath"))
            .unwrap_or_default();

        let mut entries = Vec::new();
        for entry_node in item_node
            .descendants()
            .filter(|n| n.is_element() && n.tag_name().name().eq_ignore_ascii_case("Entry"))
        {
            let key = entry_node
                .attribute("Type")
                .or_else(|| entry_node.attribute("Key"))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            let raw_val = entry_node.attribute("Value").unwrap_or_default();
            if let Some(key) = key {
                entries.push(MashupMetadataEntry {
                    key,
                    value: MetadataValue::parse(raw_val),
                });
            }
        }
        if !item_type.is_empty() || !item_path.is_empty() || !entries.is_empty() {
            items.push(MashupMetadataItem {
                item_type,
                item_path,
                entries,
            });
        }
    }
    Some(MashupMetadata {
        items,
        content_bytes: blob.content.len(),
    })
}

/// Serializes a [`MashupContainer`] back into MS-QDEFF `DataMashup` bytes,
/// preserving `permission_bindings` opaquely and optionally keeping `trailing`.
#[must_use]
pub fn serialize_data_mashup(container: &MashupContainer, keep_trailing: bool) -> Vec<u8> {
    mashup_mechanics::serialize(container, keep_trailing)
}

/// Decodes an MS-QDEFF `DataMashup` binary stream using [`ZipContainer`] limits.
///
/// # Errors
/// Returns [`DataMashupError`] if the stream is truncated, has an unsupported
/// version, or its embedded ZIP violates `limits`.
pub fn parse_data_mashup(
    bytes: &[u8],
    limits: &Limits,
) -> Result<DataMashupPackage, DataMashupError> {
    let version = read_u32_le(bytes, 0)?;
    if version != 0 {
        return Err(DataMashupError::UnsupportedVersion { version });
    }
    let pkg_len = usize::try_from(read_u32_le(bytes, 4)?)
        .map_err(|_| DataMashupError::Truncated { offset: 4 })?;
    let pkg_end = 8usize
        .checked_add(pkg_len)
        .ok_or(DataMashupError::Truncated { offset: 8 })?;
    let pkg_bytes = bytes
        .get(8..pkg_end)
        .ok_or(DataMashupError::Truncated { offset: 8 })?;

    let zip = ZipContainer::from_bytes_labeled(pkg_bytes.to_vec(), "DataMashup", *limits)?;
    let mut entries: Vec<String> = zip
        .entries()
        .iter()
        .filter(|e| !e.is_dir)
        .map(|e| e.path.clone())
        .collect();
    entries.sort();

    let mut m_paths: Vec<String> = entries
        .iter()
        .filter(|p| p.to_ascii_lowercase().ends_with(".m"))
        .cloned()
        .collect();
    // Put Formulas/Section1.m first when present.
    if let Some(pos) = m_paths
        .iter()
        .position(|p| p.eq_ignore_ascii_case("Formulas/Section1.m"))
    {
        let first = m_paths.remove(pos);
        m_paths.insert(0, first);
    }

    let mut m_sources = Vec::with_capacity(m_paths.len());
    for path in m_paths {
        let raw = zip.read(&path)?;
        if raw.len() > M_MAX_BYTES {
            continue;
        }
        let text = decode_text(&raw)
            .text
            .trim_start_matches('\u{feff}')
            .to_owned();
        m_sources.push(DataMashupSource { path, text });
    }

    let package_xml = entries
        .iter()
        .find(|p| p.eq_ignore_ascii_case("Config/Package.xml"))
        .and_then(|p| zip.read(p).ok())
        .and_then(|raw| parse_package_xml(&raw));

    let mut pos = pkg_end;
    let (permissions_bytes, permissions) =
        if let Some((slice, next)) = read_section_slice(bytes, pos)? {
            pos = next;
            (Some(slice.len()), parse_permissions_xml(slice))
        } else {
            (None, None)
        };
    let (metadata_bytes, metadata) = if let Some((slice, next)) = read_section_slice(bytes, pos)? {
        pos = next;
        (Some(slice.len()), parse_metadata_section(slice))
    } else {
        (None, None)
    };
    let permission_bindings_bytes = read_section_slice(bytes, pos)?.map(|(slice, _)| slice.len());
    let raw_container = mashup_mechanics::parse(bytes).ok();

    Ok(DataMashupPackage {
        entries,
        m_sources,
        permissions_bytes,
        metadata_bytes,
        permission_bindings_bytes,
        package_xml,
        permissions,
        metadata,
        raw_container,
    })
}

fn resolve_group_folders(groups: &[MashupQueryGroup]) -> HashMap<String, String> {
    const MAX_DEPTH: usize = 32;
    let by_id: HashMap<&str, &MashupQueryGroup> =
        groups.iter().map(|g| (g.id.as_str(), g)).collect();
    let mut resolved = HashMap::new();
    for g in groups {
        let mut parts = vec![g.name.as_str()];
        let mut cur = g.parent_id.as_deref();
        let mut seen = HashSet::new();
        seen.insert(g.id.as_str());
        for _ in 0..MAX_DEPTH {
            let Some(pid) = cur else {
                break;
            };
            if !seen.insert(pid) {
                break;
            }
            let Some(parent) = by_id.get(pid) else {
                break;
            };
            parts.push(parent.name.as_str());
            cur = parent.parent_id.as_deref();
        }
        parts.reverse();
        resolved.insert(g.id.clone(), parts.join("\\"));
    }
    resolved
}

pub(crate) fn apply_mashup_metadata(
    model: &mut pbi_model::Model,
    pkg: &DataMashupPackage,
    diags: &mut Vec<Diagnostic>,
    origin_file: &str,
) {
    let Some(meta) = &pkg.metadata else {
        return;
    };
    let groups = meta.query_groups();
    let group_folders = resolve_group_folders(&groups);

    let mut known_folders: BTreeSet<String> = model
        .query_groups
        .iter()
        .map(|g| g.folder.clone())
        .collect();
    for g in &groups {
        let folder = group_folders
            .get(&g.id)
            .cloned()
            .unwrap_or_else(|| g.name.clone());
        if known_folders.insert(folder.clone()) {
            model.query_groups.push(QueryGroup {
                folder,
                description: g.description.clone(),
                ..QueryGroup::default()
            });
        }
    }

    let mut query_to_group: HashMap<String, String> = HashMap::new();
    let mut disabled_load_queries: Vec<String> = Vec::new();
    for item in &meta.items {
        let Some(qname) = item.query_name() else {
            continue;
        };
        if let Some(gid) = item.str_entry("QueryGroupID")
            && let Some(folder) = group_folders.get(gid)
        {
            query_to_group.insert(qname.to_ascii_lowercase(), folder.clone());
        }
        let load_disabled = item.bool_entry("LoadToReportDisabled") == Some(true)
            || item.bool_entry("FillEnabled") == Some(false);
        if load_disabled {
            disabled_load_queries.push(qname.to_owned());
        }
    }

    for expr in &mut model.expressions {
        if expr.query_group.is_none()
            && let Some(folder) = query_to_group.get(&expr.name.to_ascii_lowercase())
        {
            expr.query_group = Some(folder.clone());
        }
    }
    for table in &mut model.tables {
        if let Some(folder) = query_to_group.get(&table.name.to_ascii_lowercase()) {
            for part in &mut table.partitions {
                if matches!(part.source, PartitionSource::M { .. }) && part.query_group.is_none() {
                    part.query_group = Some(folder.clone());
                }
            }
        }
    }

    if !groups.is_empty() || !disabled_load_queries.is_empty() {
        let mut notes = Vec::new();
        if !groups.is_empty() {
            notes.push(format!("{} query group(s)", groups.len()));
        }
        if !disabled_load_queries.is_empty() {
            notes.push(format!(
                "{} load-disabled quer{}",
                disabled_load_queries.len(),
                if disabled_load_queries.len() == 1 {
                    "y"
                } else {
                    "ies"
                }
            ));
        }
        diags.push(
            Diagnostic::info(
                codes::MASHUP,
                format!("DataMashup metadata applied ({})", notes.join(", ")),
            )
            .with_origin(Origin::file(origin_file)),
        );
    }
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u8;
    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            break;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

/// Scans `/customXml/*.xml` inside an Excel workbook container for Base64-encoded
/// `DataMashup` / `DataExplorer` parts accepted by [`mashup_mechanics::excel_root_accepted`].
pub(crate) fn extract_excel_custom_xml_mashups(
    container: &dyn Container,
    limits: &Limits,
) -> Vec<(String, DataMashupPackage)> {
    let mut results = Vec::new();
    let mut paths: Vec<String> = container
        .entries()
        .iter()
        .filter(|e| {
            !e.is_dir
                && e.path.to_ascii_lowercase().starts_with("customxml/")
                && e.path.to_ascii_lowercase().ends_with(".xml")
        })
        .map(|e| e.path.clone())
        .collect();
    paths.sort();

    for path in paths {
        let Ok(raw) = container.read(&path) else {
            continue;
        };
        let Some(doc) = parse_xml_safe(&raw) else {
            continue;
        };
        let root = doc.root_element();
        let ns = root.tag_name().namespace().unwrap_or_default();
        let local = root.tag_name().name();
        if !mashup_mechanics::excel_root_accepted(ns, local) {
            continue;
        }
        let b64: String = root.children().filter_map(|n| n.text()).collect();
        let Some(decoded) = decode_base64(&b64) else {
            continue;
        };
        if let Ok(pkg) = parse_data_mashup(&decoded, limits) {
            results.push((path, pkg));
        }
    }
    results
}

/// Decodes `DataMashup` from a package container and merges shared M
/// expressions/parameters not already present in the model's M partitions or
/// named expressions.
pub(crate) fn read_into_builder(b: &mut Builder<'_>) {
    let bytes = match b.container.read("DataMashup") {
        Ok(bytes) => bytes,
        Err(e) => {
            b.diag(
                Diagnostic::warning(codes::READ_FAILED, format!("DataMashup: {e}"))
                    .with_origin(Origin::file("DataMashup")),
            );
            return;
        }
    };
    let pkg = match parse_data_mashup(&bytes, &b.opts.limits) {
        Ok(pkg) => pkg,
        Err(e) => {
            b.diag(
                Diagnostic::warning(codes::READ_FAILED, format!("DataMashup: {e}"))
                    .with_origin(Origin::file("DataMashup")),
            );
            return;
        }
    };

    merge_mashup_package_into_builder(b, &pkg, "DataMashup");
}

pub(crate) fn merge_mashup_package_into_builder(
    b: &mut Builder<'_>,
    pkg: &DataMashupPackage,
    origin_prefix: &str,
) {
    let mut total_shared = 0usize;
    let mut added_expressions = 0usize;

    let mut existing: HashSet<String> = HashSet::new();
    if let Some(model) = &b.doc.model {
        for expr in &model.expressions {
            existing.insert(expr.name.to_ascii_lowercase());
        }
        for table in &model.tables {
            if table
                .partitions
                .iter()
                .any(|p| matches!(p.source, PartitionSource::M { .. }))
            {
                existing.insert(table.name.to_ascii_lowercase());
            }
        }
    }

    for src in &pkg.m_sources {
        let origin = format!("{origin_prefix}!{}", src.path);
        let parsed = parse_m(&src.text, "Section1", &origin, &mut b.doc.diagnostics);
        for member in parsed.members.into_iter().filter(|m| m.shared) {
            total_shared += 1;
            let key = member.name.to_ascii_lowercase();
            if let Some(model) = b.doc.model.as_mut()
                && existing.insert(key)
            {
                let mut expr = NamedExpression::m(member.name, &member.text);
                expr.origin = Some(Origin::file(&origin).with_line(member.line));
                model.expressions.push(expr);
                added_expressions += 1;
            }
        }
    }

    if let Some(model) = b.doc.model.as_mut() {
        apply_mashup_metadata(model, pkg, &mut b.doc.diagnostics, origin_prefix);
    }

    let mut details = vec![
        format!("{} entries", pkg.entries.len()),
        format!("{} .m file(s)", pkg.m_sources.len()),
        format!(
            "{total_shared} shared quer{}",
            if total_shared == 1 { "y" } else { "ies" }
        ),
    ];
    if added_expressions > 0 {
        details.push(format!("{added_expressions} added as shared expression(s)"));
    }
    if let Some(n) = pkg.permissions_bytes {
        details.push(format!("permissions {n} B"));
    }
    if let Some(n) = pkg.metadata_bytes {
        details.push(format!("metadata {n} B"));
    }
    b.diag(
        Diagnostic::info(
            codes::MASHUP,
            format!("DataMashup decoded ({})", details.join(", ")),
        )
        .with_origin(Origin::file(origin_prefix)),
    );
}

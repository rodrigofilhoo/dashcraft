//! DataMashup container (REIMPLEMENTED from the recovered layout, see
//! powerbi-extraction/spec-06/17-data-mashup/README.md).

#[derive(Debug, Clone, PartialEq)]
pub struct Container {
    pub version: i32,
    pub package_parts: Vec<u8>,
    pub permissions: Vec<u8>,
    pub metadata: Vec<u8>,
    pub permission_bindings: Vec<u8>,
    pub trailing: Vec<u8>,
}

#[derive(Debug, PartialEq)]
pub enum ParseError {
    Truncated(&'static str),
    BadVersion(i32),
    NegativeLength(&'static str),
    LengthExceedsData(&'static str, i64, usize),
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn i32(&mut self, what: &'static str) -> Result<i32, ParseError> {
        if self.data.len() - self.pos < 4 {
            return Err(ParseError::Truncated(what));
        }
        let v = i32::from_le_bytes(self.data[self.pos..self.pos + 4].try_into().unwrap());
        self.pos += 4;
        Ok(v)
    }
    fn blob(&mut self, what: &'static str) -> Result<Vec<u8>, ParseError> {
        let n = self.i32(what)?;
        if n < 0 {
            return Err(ParseError::NegativeLength(what));
        }
        let remaining = self.data.len() - self.pos;
        // Never trust the length as an allocation size.
        if n as usize > remaining {
            return Err(ParseError::LengthExceedsData(what, n as i64, remaining));
        }
        let v = self.data[self.pos..self.pos + n as usize].to_vec();
        self.pos += n as usize;
        Ok(v)
    }
}

pub fn parse(data: &[u8]) -> Result<Container, ParseError> {
    let mut r = Reader { data, pos: 0 };
    let version = r.i32("version")?;
    if version != 0 {
        return Err(ParseError::BadVersion(version));
    }
    let package_parts = r.blob("PackageParts")?;
    let permissions = r.blob("Permissions")?;
    let metadata = r.blob("Metadata")?;
    let permission_bindings = r.blob("PermissionBindings")?;
    let trailing = data[r.pos..].to_vec();
    Ok(Container { version, package_parts, permissions, metadata, permission_bindings, trailing })
}

pub fn serialize(c: &Container, keep_trailing: bool) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&c.version.to_le_bytes());
    for b in [&c.package_parts, &c.permissions, &c.metadata, &c.permission_bindings] {
        out.extend_from_slice(&(b.len() as i32).to_le_bytes());
        out.extend_from_slice(b);
    }
    if keep_trailing {
        out.extend_from_slice(&c.trailing);
    }
    out
}

/// Metadata blob: int32 version(0), int32 xmlLen, xml, int32 contentLen, content.
#[derive(Debug, PartialEq)]
pub struct MetadataBlob {
    pub xml: String,
    pub content: Vec<u8>,
}

pub fn parse_metadata(data: &[u8]) -> Result<MetadataBlob, ParseError> {
    let mut r = Reader { data, pos: 0 };
    let v = r.i32("metadata version")?;
    if v != 0 {
        return Err(ParseError::BadVersion(v));
    }
    let xml = r.blob("MetadataXml")?;
    let content = r.blob("MetadataContent")?;
    Ok(MetadataBlob { xml: String::from_utf8_lossy(&xml).into_owned(), content })
}

pub fn serialize_metadata(m: &MetadataBlob) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&0i32.to_le_bytes());
    out.extend_from_slice(&(m.xml.len() as i32).to_le_bytes());
    out.extend_from_slice(m.xml.as_bytes());
    out.extend_from_slice(&(m.content.len() as i32).to_le_bytes());
    out.extend_from_slice(&m.content);
    out
}

/// Excel wrapper: customXml root `DataMashup` in one of the accepted namespaces.
pub fn excel_root_accepted(namespace: &str, local_name: &str) -> bool {
    ((namespace == "http://schemas.microsoft.com/DataMashup"
        || namespace == "http://schemas.microsoft.com/DataMashup/Temp")
        && local_name == "DataMashup")
        || ((namespace == "http://schemas.microsoft.com/DataExplorer"
            || namespace == "http://schemas.microsoft.com/DataExplorer/Temp")
            && local_name == "DataExplorer")
}

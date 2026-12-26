//! Puts a `.gltf` and the files it names into one `.glb` in memory, so that the `.glb` reader and
//! its guards apply. The glTF crate's own file loader reads any path or URI, so it is not used.

use std::path::Path;

use serde_json::{Map, Value};

use crate::model::MAX_MODEL_BYTES;
use crate::{bounded, link, text};

/// Reads the file at this path, relative to the `.gltf`, of at most this many bytes.
pub type ReadFile<'a> = dyn FnMut(&str, u64) -> Result<Vec<u8>, String> + 'a;

/// Reads files of `folder`, and none that a link would take out of it.
pub fn folder_reader(folder: &Path) -> impl FnMut(&str, u64) -> Result<Vec<u8>, String> + '_ {
    move |rel, max_bytes| {
        let missing = |_| text::model_file_missing(rel);
        let root = folder.canonicalize().map_err(missing)?;
        let path = folder.join(rel).canonicalize().map_err(missing)?;
        if !link::is_under(&root, &path) {
            return Err(text::model_file_outside(rel));
        }
        if !path.is_file() {
            return Err(text::model_file_missing(rel));
        }
        bounded::read_file(&path, max_bytes).map_err(|error| {
            if bounded::is_too_large(&error) {
                text::model_files_too_large().to_owned()
            } else {
                format!("{rel}: {error}")
            }
        })
    }
}

/// The path a relative URI names. `None` when it leaves the folder or is not well formed.
fn uri_path(uri: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(uri.len());
    let mut rest = uri.bytes();
    while let Some(byte) = rest.next() {
        if byte != b'%' {
            bytes.push(byte);
            continue;
        }
        let digit = |b: Option<u8>| (b? as char).to_digit(16);
        let (high, low) = (digit(rest.next())?, digit(rest.next())?);
        bytes.push((high * 16 + low) as u8);
    }
    let path = String::from_utf8(bytes).ok()?;
    if path.starts_with('/') || path.chars().any(char::is_control) {
        return None;
    }
    let parts: Vec<&str> = path.split('/').filter(|part| *part != ".").collect();
    let path = parts.join("/");
    link::is_safe_rel(&path).then_some(path)
}

fn damaged() -> String {
    text::model_damaged().into()
}

/// The bytes being packed, and how many more may be read.
struct Pack<'a, 'r> {
    bin: Vec<u8>,
    left: u64,
    read: &'a mut ReadFile<'r>,
}

impl Pack<'_, '_> {
    /// Appends what `uri` holds, and says where it starts and how long it is.
    fn append(&mut self, uri: &str) -> Result<(usize, usize), String> {
        let bytes = if let Some(data) = uri.strip_prefix("data:") {
            let (_, encoded) = data.split_once(";base64,").ok_or_else(damaged)?;
            base64::decode(encoded).map_err(|_| damaged())?
        } else {
            let path = uri_path(uri).ok_or_else(|| text::model_file_outside(uri))?;
            (self.read)(&path, self.left)?
        };
        self.left = self
            .left
            .checked_sub(bytes.len() as u64)
            .ok_or_else(|| text::model_files_too_large().to_owned())?;
        // A .glb's views start on a multiple of four.
        self.bin.resize(self.bin.len().next_multiple_of(4), 0);
        let start = self.bin.len();
        self.bin.extend_from_slice(&bytes);
        Ok((start, bytes.len()))
    }
}

fn list<'a>(doc: &'a mut Map<String, Value>, key: &str) -> Result<&'a mut Vec<Value>, String> {
    doc.entry(key)
        .or_insert_with(|| Value::Array(Vec::new()))
        .as_array_mut()
        .ok_or_else(damaged)
}

/// The `.glb` that holds the same model as the `.gltf` in `json`.
pub fn pack(json: &[u8], read: &mut ReadFile<'_>) -> Result<Vec<u8>, String> {
    let left = MAX_MODEL_BYTES
        .checked_sub(json.len() as u64)
        .ok_or_else(|| text::model_files_too_large().to_owned())?;
    // Some exporters start the file with a byte order mark.
    let json = json.strip_prefix(b"\xef\xbb\xbf").unwrap_or(json);
    let mut doc: Map<String, Value> = serde_json::from_slice(json).map_err(|_| damaged())?;
    let mut pack = Pack {
        bin: Vec::new(),
        left,
        read,
    };

    let mut buffers = Vec::new();
    for buffer in list(&mut doc, "buffers")? {
        let uri = buffer
            .get("uri")
            .and_then(Value::as_str)
            .ok_or_else(damaged)?;
        let (start, len) = pack.append(uri)?;
        let declared = buffer.get("byteLength").and_then(Value::as_u64);
        if declared.is_none_or(|declared| declared > len as u64) {
            return Err(damaged());
        }
        buffers.push((start as u64, len as u64));
    }
    let views = list(&mut doc, "bufferViews")?;
    for view in views.iter_mut() {
        let view = view.as_object_mut().ok_or_else(damaged)?;
        let number = |key: &str| view.get(key).and_then(Value::as_u64);
        let buffer = number("buffer").and_then(|i| buffers.get(usize::try_from(i).ok()?));
        let &(start, len) = buffer.ok_or_else(damaged)?;
        let offset = number("byteOffset").unwrap_or(0);
        let end = number("byteLength").and_then(|l| offset.checked_add(l));
        // A view past its own buffer would reach into the next one.
        if end.is_none_or(|end| end > len) {
            return Err(damaged());
        }
        view.insert("buffer".into(), 0.into());
        view.insert("byteOffset".into(), (start + offset).into());
    }
    let mut view_count = views.len();

    let mut added = Vec::new();
    for image in list(&mut doc, "images")? {
        let image = image.as_object_mut().ok_or_else(damaged)?;
        if image.contains_key("bufferView") {
            image.remove("uri");
            continue;
        }
        let Some(Value::String(uri)) = image.remove("uri") else {
            return Err(damaged());
        };
        let (start, len) = pack.append(&uri)?;
        let mime = match &pack.bin[start..] {
            [0x89, b'P', b'N', b'G', ..] => "image/png",
            [0xff, 0xd8, ..] => "image/jpeg",
            _ => return Err(text::model_texture_kind().into()),
        };
        image.insert("mimeType".into(), mime.into());
        image.insert("bufferView".into(), view_count.into());
        view_count += 1;
        added.push(serde_json::json!({"buffer": 0, "byteOffset": start, "byteLength": len}));
    }
    list(&mut doc, "bufferViews")?.extend(added);

    pack.bin.resize(pack.bin.len().next_multiple_of(4), 0);
    doc.insert(
        "buffers".into(),
        serde_json::json!([{ "byteLength": pack.bin.len() }]),
    );
    glb(&Value::Object(doc), &pack.bin)
}

fn glb(doc: &Value, bin: &[u8]) -> Result<Vec<u8>, String> {
    let mut json = serde_json::to_vec(doc).map_err(|_| damaged())?;
    json.resize(json.len().next_multiple_of(4), b' ');
    let total = 12 + 8 + json.len() + 8 + bin.len();
    let length = |n: usize| u32::try_from(n).map_err(|_| text::model_files_too_large().to_owned());
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&length(total)?.to_le_bytes());
    out.extend_from_slice(&length(json.len())?.to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&json);
    out.extend_from_slice(&length(bin.len())?.to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(bin);
    Ok(out)
}

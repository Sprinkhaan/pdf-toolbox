use lopdf::{dictionary, Document, Object, Stream};
use regex::Regex;
use std::sync::LazyLock;

const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const LIMIT: usize = 16 * 1024 * 1024;

static ENCODING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)encoding\s*=\s*(?:"[^"]*"|'[^']*')"#).expect("valid encoding regex")
});

pub(super) fn read(document: &Document) -> Result<Option<String>, String> {
    let error = |error| format!("XMP lezen is mislukt. {error}");
    let catalog = document.catalog().map_err(error)?;
    if !catalog.has(b"Metadata") {
        return Ok(None);
    }
    let metadata = catalog.get_deref(b"Metadata", document).map_err(error)?;
    if metadata == &Object::Null {
        return Ok(None);
    }
    let stream = metadata.as_stream().map_err(error)?;
    let bytes = stream.get_plain_content_with_limit(LIMIT).map_err(error)?;
    decode(&bytes).map(normalize_encoding).map(Some)
}

fn decode(bytes: &[u8]) -> Result<String, String> {
    let error = || "De tekstcodering van dit XMP-pakket kon niet worden gelezen.".to_string();
    let (bytes, width, little) = match bytes {
        [0, 0, 254, 255, rest @ ..] => (rest, 4, false),
        [255, 254, 0, 0, rest @ ..] => (rest, 4, true),
        [254, 255, rest @ ..] => (rest, 2, false),
        [255, 254, rest @ ..] => (rest, 2, true),
        [0, 0, 0, b'<', ..] => (bytes, 4, false),
        [b'<', 0, 0, 0, ..] => (bytes, 4, true),
        [0, b'<', ..] => (bytes, 2, false),
        [b'<', 0, ..] => (bytes, 2, true),
        _ => {
            return std::str::from_utf8(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(bytes))
                .map(str::to_owned)
                .map_err(|_| error());
        }
    };
    if !bytes.len().is_multiple_of(width) {
        return Err(error());
    }
    if width == 2 {
        let words = bytes.as_chunks::<2>().0.iter().map(|&word| {
            if little {
                u16::from_le_bytes(word)
            } else {
                u16::from_be_bytes(word)
            }
        });
        char::decode_utf16(words)
            .collect::<Result<String, _>>()
            .map_err(|_| error())
    } else {
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&word| {
                let scalar = if little {
                    u32::from_le_bytes(word)
                } else {
                    u32::from_be_bytes(word)
                };
                char::from_u32(scalar).ok_or_else(error)
            })
            .collect()
    }
}

fn normalize_encoding(mut xml: String) -> String {
    let is_declaration = xml
        .strip_prefix("<?xml")
        .and_then(|rest| rest.chars().next())
        .is_some_and(|character| character.is_ascii_whitespace());
    if let Some(end) = xml.find("?>").filter(|_| is_declaration) {
        let declaration = ENCODING.replace(&xml[..end], r#"encoding="UTF-8""#);
        if let std::borrow::Cow::Owned(declaration) = declaration {
            xml.replace_range(..end, &declaration);
        }
    }
    xml
}

pub(super) fn update(document: &mut Document, xml: &str) -> Result<(), String> {
    if xml.len() > LIMIT {
        return Err("Het XMP-pakket is groter dan 16 MB.".into());
    }
    let xml = normalize_encoding(xml.trim_start_matches('\u{feff}').to_owned());
    let parsed =
        roxmltree::Document::parse(&xml).map_err(|error| format!("Ongeldige XMP-XML. {error}"))?;
    if !parsed
        .descendants()
        .any(|node| node.has_tag_name((RDF, "RDF")))
    {
        return Err("Voeg een rdf:RDF-element toe aan de XMP-XML.".into());
    }

    let error = |error| format!("XMP opslaan is mislukt. {error}");
    let catalog = document.catalog().map_err(error)?;
    if let Ok(Object::Stream(_)) = catalog.get_deref(b"Metadata", document) {
        let id = catalog
            .get(b"Metadata")
            .and_then(Object::as_reference)
            .map_err(error)?;
        let stream = document
            .get_object_mut(id)
            .map_err(error)?
            .as_stream_mut()
            .map_err(error)?;
        stream.set_plain_content(xml.into_bytes());
    } else {
        let stream = Stream::new(
            dictionary! { "Type" => "Metadata", "Subtype" => "XML" },
            xml.into_bytes(),
        );
        let id = document.add_object(stream);
        document.catalog_mut().map_err(error)?.set("Metadata", id);
    }
    Ok(())
}

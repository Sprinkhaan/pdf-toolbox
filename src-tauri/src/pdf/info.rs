use lopdf::{decode_text_string, text_string, Dictionary, Document, Object, Writer};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Kind {
    Text,
    Name,
    Boolean,
    Integer,
    Real,
    Raw,
}

#[derive(Deserialize, PartialEq, Serialize)]
pub(super) struct Field {
    pub key: String,
    pub kind: Kind,
    pub value: String,
}

fn name_text(name: &[u8]) -> String {
    let mut bytes = Vec::new();
    Writer::write_object(&mut bytes, &Object::Name(name.to_vec())).expect("write to Vec");
    String::from_utf8_lossy(&bytes[1..]).into_owned()
}

fn parse_name(input: &str) -> Result<Vec<u8>, String> {
    let mut bytes = input.as_bytes().iter().copied();
    let mut name = Vec::new();
    while let Some(byte) = bytes.next() {
        let byte = if byte == b'#' {
            let digit = |byte: u8| char::from(byte).to_digit(16);
            let hi = bytes.next().and_then(digit);
            let lo = bytes.next().and_then(digit);
            match (hi, lo) {
                (Some(hi), Some(lo)) => (hi * 16 + lo) as u8,
                _ => return Err(format!("Ongeldige #xx-escape in PDF-naam ‘{input}’.")),
            }
        } else {
            byte
        };
        name.push(byte);
    }
    if name.is_empty() || name.contains(&0) {
        return Err("Een PDF-naam mag geen lege waarde of NUL-teken bevatten.".into());
    }
    Ok(name)
}

fn dictionary(document: &Document) -> Result<Option<&Dictionary>, String> {
    if !document.trailer.has(b"Info") {
        return Ok(None);
    }
    let error = |error| format!("De documentinformatie is ongeldig. {error}");
    let info = document
        .trailer
        .get_deref(b"Info", document)
        .map_err(error)?;
    match info {
        Object::Null => Ok(None),
        value => value.as_dict().map(Some).map_err(error),
    }
}

pub(super) fn read(document: &Document) -> Result<Vec<Field>, String> {
    let mut fields = Vec::new();
    if let Some(info) = dictionary(document)? {
        for (key, stored) in info.iter() {
            let object = info.get_deref(key, document).unwrap_or(stored);
            let (kind, value) = match object {
                Object::String(..) => decode_text_string(object)
                    .map(|value| (Kind::Text, value))
                    .unwrap_or_else(|_| raw(object)),
                Object::Name(name) => (Kind::Name, name_text(name)),
                Object::Boolean(value) => (Kind::Boolean, value.to_string()),
                Object::Integer(value) => (Kind::Integer, value.to_string()),
                Object::Real(value) => (Kind::Real, value.to_string()),
                _ => raw(object),
            };
            fields.push(Field {
                key: name_text(key),
                kind,
                value,
            });
        }
    }
    Ok(fields)
}

fn raw(object: &Object) -> (Kind, String) {
    let mut bytes = Vec::new();
    let value = match object {
        Object::Stream(_) => "PDF-stream".into(),
        _ => {
            Writer::write_object(&mut bytes, object).expect("write to Vec");
            String::from_utf8_lossy(&bytes).into_owned()
        }
    };
    (Kind::Raw, value)
}

fn field_value(field: &Field) -> Result<Object, String> {
    let text = &field.value;
    let invalid = || {
        format!(
            "Ongeldige waarde voor ‘{}’. Controleer het gekozen gegevenstype.",
            field.key
        )
    };
    Ok(match field.kind {
        Kind::Text => text_string(text),
        Kind::Name => Object::Name(parse_name(text)?),
        Kind::Boolean => Object::Boolean(text.parse().map_err(|_| invalid())?),
        Kind::Integer => Object::Integer(text.parse().map_err(|_| invalid())?),
        Kind::Real => Object::Real(
            text.parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())
                .ok_or_else(invalid)?,
        ),
        Kind::Raw => {
            return Err(format!(
                "Kies een nieuw gegevenstype om de samengestelde waarde ‘{}’ te vervangen.",
                field.key
            ))
        }
    })
}

pub(super) fn update(
    document: &mut Document,
    before: &[Field],
    after: &[Field],
) -> Result<(), String> {
    if before == after {
        return Ok(());
    }

    let mut info = dictionary(document)?.cloned().unwrap_or_default();
    let mut kept = BTreeSet::new();
    for field in after {
        let key = parse_name(&field.key)?;
        if !kept.insert(key.clone()) {
            return Err(format!(
                "Het veld ‘{}’ komt meer dan één keer voor.",
                field.key
            ));
        }
        let canonical_name = name_text(&key);
        if before.iter().any(|old| {
            old.key == canonical_name && old.kind == field.kind && old.value == field.value
        }) {
            continue;
        }
        info.set(key, field_value(field)?);
    }
    let removed: Vec<_> = info
        .iter()
        .filter(|(key, _)| !kept.contains(*key))
        .map(|(key, _)| key.clone())
        .collect();
    for key in removed {
        info.remove(&key);
    }

    if let Ok(Object::Reference(id)) = document.trailer.get(b"Info") {
        *document
            .get_object_mut(*id)
            .map_err(|error| format!("Metadata wijzigen is mislukt. {error}"))? = info.into();
    } else {
        let id = document.add_object(info);
        document.trailer.set("Info", id);
    }
    Ok(())
}

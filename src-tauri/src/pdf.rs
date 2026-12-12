mod info;
mod pages;
mod xmp;

use lopdf::{Document, Object};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tempfile::NamedTempFile;

const CHANGED: &str =
    "Dit bestand is buiten de app gewijzigd. Open de PDF opnieuw voordat je opslaat.";
static SAVE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Default, Deserialize, PartialEq, Serialize)]
pub struct Metadata {
    fields: Vec<info::Field>,
    xmp: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfFile {
    path: PathBuf,
    name: String,
    revision: String,
    page_count: usize,
    metadata: Metadata,
    xmp_error: Option<String>,
    signed: bool,
}

#[tauri::command]
pub async fn open_pdf(path: PathBuf) -> Result<PdfFile, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let path = dunce::canonicalize(path)
            .map_err(|error| format!("Bestand openen is mislukt. {error}"))?;
        let (document, revision) = load(&path)?;
        describe(path, revision, &document)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn pdf_preview(path: PathBuf, revision: String) -> Result<tauri::ipc::Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = read_pdf_bytes(&path)?;
        if fingerprint(&bytes) != revision {
            return Err(CHANGED.into());
        }
        Ok(tauri::ipc::Response::new(bytes))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn save_pdf(
    path: PathBuf,
    revision: String,
    metadata: Metadata,
    page_order: Option<Vec<u32>>,
) -> Result<PdfFile, String> {
    tauri::async_runtime::spawn_blocking(move || {
        save(path, &revision, metadata, page_order.as_deref())
    })
    .await
    .map_err(|error| error.to_string())?
}

fn read_pdf_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let attributes =
        fs::metadata(path).map_err(|error| format!("Bestand lezen is mislukt. {error}"))?;
    if !attributes.is_file() {
        return Err("Selecteer één PDF-bestand.".into());
    }
    fs::read(path).map_err(|error| format!("Bestand lezen is mislukt. {error}"))
}

fn load(path: &Path) -> Result<(Document, String), String> {
    let bytes = read_pdf_bytes(path)?;
    let document =
        Document::load_mem(&bytes).map_err(|error| format!("PDF openen is mislukt. {error}"))?;
    if document.is_encrypted() || document.encryption_state.is_some() {
        return Err("Versleutelde PDF’s worden nog niet ondersteund.".into());
    }
    document
        .catalog()
        .map_err(|error| format!("De PDF heeft geen geldige documentcatalogus. {error}"))?;
    Ok((document, fingerprint(&bytes)))
}

fn fingerprint(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn describe(path: PathBuf, revision: String, document: &Document) -> Result<PdfFile, String> {
    let (xmp, xmp_error) = match xmp::read(document) {
        Ok(xml) => (xml, None),
        Err(error) => (None, Some(error)),
    };
    Ok(PdfFile {
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        path,
        revision,
        page_count: document.get_pages().len(),
        metadata: Metadata {
            fields: info::read(document)?,
            xmp,
        },
        xmp_error,
        signed: has_signature(document),
    })
}

fn has_signature(document: &Document) -> bool {
    fn contains_signature(object: &Object) -> bool {
        match object {
            Object::Dictionary(dictionary) => {
                (dictionary.has(b"ByteRange") && dictionary.has(b"Contents"))
                    || dictionary
                        .iter()
                        .any(|(_, value)| contains_signature(value))
            }
            Object::Array(values) => values.iter().any(contains_signature),
            // Indirect objects are visited separately, so we never follow reference cycles.
            _ => false,
        }
    }

    document.objects.values().any(contains_signature)
}

fn save(
    path: PathBuf,
    revision: &str,
    metadata: Metadata,
    page_order: Option<&[u32]>,
) -> Result<PdfFile, String> {
    let _guard = SAVE_LOCK.lock().map_err(|error| error.to_string())?;
    let (mut document, current_revision) = load(&path)?;
    if current_revision != revision {
        return Err(CHANGED.into());
    }
    let mut result = describe(path, current_revision, &document)?;
    if result.signed {
        return Err("Opslaan is uitgeschakeld voor digitaal ondertekende PDF’s.".into());
    }
    let pages_changed = match page_order {
        Some(order) => pages::reorder(&mut document, order)?,
        None => false,
    };
    if result.metadata == metadata && !pages_changed {
        return Ok(result);
    }

    info::update(&mut document, &result.metadata.fields, &metadata.fields)?;
    if result.metadata.xmp != metadata.xmp {
        if result.xmp_error.is_some() {
            return Err("Dit XMP-pakket kan niet worden bewerkt doordat het onleesbaar is.".into());
        }
        let xml = metadata
            .xmp
            .as_deref()
            .ok_or("Er ontbreekt een XMP-pakket.")?;
        xmp::update(&mut document, xml)?;
    }

    result = describe(result.path, String::new(), &document)?;
    result.revision = replace_pdf(&result.path, revision, &mut document)?;
    Ok(result)
}

fn replace_pdf(path: &Path, revision: &str, document: &mut Document) -> Result<String, String> {
    let io_error = |error| format!("Bestand opslaan is mislukt. {error}");
    let attributes = fs::metadata(path).map_err(io_error)?;
    if attributes.permissions().readonly() {
        return Err("Dit bestand is alleen-lezen.".into());
    }
    let folder = path.parent().ok_or("De bestandsmap is onbekend.")?;
    let mut temporary = NamedTempFile::new_in(folder).map_err(io_error)?;
    document
        .save_to(temporary.as_file_mut())
        .map_err(|error| format!("PDF wegschrijven is mislukt. {error}"))?;
    temporary
        .as_file()
        .set_permissions(attributes.permissions())
        .map_err(io_error)?;
    temporary.as_file().sync_all().map_err(io_error)?;
    let new_revision = fingerprint(&fs::read(temporary.path()).map_err(io_error)?);

    if fingerprint(&fs::read(path).map_err(io_error)?) != revision {
        return Err(CHANGED.into());
    }
    temporary
        .persist(path)
        .map_err(|error| io_error(error.error))?;
    Ok(new_revision)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{dictionary, text_string, Stream};

    fn fixture(path: &Path) {
        let mut document = Document::with_version("1.7");
        let pages = document.new_object_id();
        let page = document.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages,
            "MediaBox" => vec![0.into(), 0.into(), 100.into(), 100.into()],
        });
        document.objects.insert(
            pages,
            dictionary! {
                "Type" => "Pages",
                "Kids" => vec![Object::Reference(page)],
                "Count" => 1,
            }
            .into(),
        );
        let catalog = document.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages,
        });
        document.trailer.set("Root", catalog);
        let info = document.add_object(dictionary! {
            "Title" => text_string("Uittreksel"),
            "Author" => text_string("Oorspronkelijke auteur"),
            "Producer" => text_string("Testproducent"),
        });
        document.trailer.set("Info", info);
        document.save(path).unwrap();
    }

    #[test]
    fn overwrites_the_opened_pdf_and_preserves_other_metadata() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("voorbeeld.pdf");
        fixture(&path);
        let (original, revision) = load(&path).unwrap();
        let mut metadata = describe(path.clone(), revision.clone(), &original)
            .unwrap()
            .metadata;
        metadata.fields.retain(|field| field.key != "Author");
        metadata
            .fields
            .iter_mut()
            .find(|field| field.key == "Title")
            .unwrap()
            .value = "Résumé — 日本語".into();
        metadata.fields.push(info::Field {
            key: "Custom#20Name".into(),
            kind: info::Kind::Boolean,
            value: "true".into(),
        });
        let edited = save(path.clone(), &revision, metadata, None).unwrap();

        let (reopened, on_disk_revision) = load(&path).unwrap();
        let fields = info::read(&reopened).unwrap();
        let field = |key: &str| fields.iter().find(|field| field.key == key);
        assert_eq!(field("Title").unwrap().value, "Résumé — 日本語");
        assert!(field("Author").is_none());
        assert_eq!(field("Producer").unwrap().value, "Testproducent");
        assert!(field("Custom#20Name").unwrap().kind == info::Kind::Boolean);
        assert_eq!(reopened.get_pages().len(), 1);
        assert_eq!(edited.revision, on_disk_revision);
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);

        let error = save(path.clone(), &revision, Metadata::default(), None)
            .err()
            .unwrap();
        assert_eq!(error, CHANGED);
        assert_eq!(fingerprint(&fs::read(path).unwrap()), on_disk_revision);
    }

    fn page_tree_fixture(path: &Path) -> Vec<lopdf::ObjectId> {
        let mut document = Document::with_version("1.7");
        let root = document.new_object_id();
        let mut branches = Vec::new();
        let mut pages = Vec::new();
        for (marker, rotation) in [("A", 0), ("B", 90)] {
            let branch = document.new_object_id();
            let resources = document.add_object(dictionary! { "Marker" => marker });
            let children = (0..2)
                .map(|index| {
                    let content = document.add_object(Stream::new(
                        dictionary! {},
                        format!("% {marker}{index}\nq Q").into_bytes(),
                    ));
                    let mut page = dictionary! {
                        "Type" => "Page",
                        "Parent" => branch,
                        "Contents" => content,
                    };
                    if marker == "B" && index == 0 {
                        page.set("Rotate", 180);
                    }
                    let id = document.add_object(page);
                    pages.push(id);
                    Object::Reference(id)
                })
                .collect::<Vec<_>>();
            document.objects.insert(
                branch,
                dictionary! {
                    "Type" => "Pages",
                    "Parent" => root,
                    "Kids" => children,
                    "Count" => 2,
                    "Resources" => resources,
                    "CropBox" => vec![1.into(), 2.into(), 90.into(), 95.into()],
                    "Rotate" => rotation,
                }
                .into(),
            );
            branches.push(Object::Reference(branch));
        }
        document.objects.insert(
            root,
            dictionary! {
                "Type" => "Pages",
                "Kids" => branches,
                "Count" => 4,
                "MediaBox" => vec![0.into(), 0.into(), 100.into(), 100.into()],
            }
            .into(),
        );
        let catalog = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
        document.trailer.set("Root", catalog);
        document.save(path).unwrap();
        pages
    }

    #[test]
    fn saves_reordered_pages_and_metadata_without_losing_page_contents_or_inheritance() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("pagina-volgorde.pdf");
        let ids = page_tree_fixture(&path);
        let (original, revision) = load(&path).unwrap();
        let mut draft = describe(path.clone(), revision.clone(), &original)
            .unwrap()
            .metadata;
        draft.fields.push(info::Field {
            key: "Title".into(),
            kind: info::Kind::Text,
            value: "Vier pagina’s".into(),
        });
        save(path.clone(), &revision, draft, Some(&[2, 4, 1, 3])).unwrap();

        let (reopened, _) = load(&path).unwrap();
        assert_eq!(
            reopened.page_iter().collect::<Vec<_>>(),
            vec![ids[1], ids[3], ids[0], ids[2]]
        );
        for ((id, rotation), marker) in ids
            .into_iter()
            .zip([0, 0, 180, 90])
            .zip([b"A", b"A", b"B", b"B"])
        {
            let page = reopened.get_object(id).unwrap().as_dict().unwrap();
            assert_eq!(page.get(b"Rotate").unwrap().as_i64().unwrap(), rotation);
            assert!(page.has(b"CropBox"));
            let resources = page
                .get_deref(b"Resources", &reopened)
                .unwrap()
                .as_dict()
                .unwrap();
            assert_eq!(resources.get(b"Marker").unwrap().as_name().unwrap(), marker);
            assert_eq!(
                reopened.get_page_content_with_limit(id, 1024).unwrap(),
                original.get_page_content_with_limit(id, 1024).unwrap()
            );
        }
        assert_eq!(info::read(&reopened).unwrap()[0].value, "Vier pagina’s");
    }

    #[test]
    fn invalid_or_unchanged_page_orders_leave_the_file_untouched() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("vier-paginas.pdf");
        page_tree_fixture(&path);
        let (_, revision) = load(&path).unwrap();
        for order in [&[1, 1, 3, 4][..], &[0, 2, 3, 4], &[1, 2, 3, 5], &[1, 2]] {
            assert!(save(path.clone(), &revision, Metadata::default(), Some(order)).is_err());
            assert_eq!(fingerprint(&fs::read(&path).unwrap()), revision);
        }
        let saved = save(
            path.clone(),
            &revision,
            Metadata::default(),
            Some(&[1, 2, 3, 4]),
        )
        .unwrap();
        assert_eq!(saved.revision, revision);
        assert_eq!(fingerprint(&fs::read(path).unwrap()), revision);
    }

    const XMP: &str = r#"<?xml version="1.0" encoding="UTF-16"?>
<?xpacket begin=""?><r:RDF xmlns:r="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <r:Description xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmlns:custom="urn:custom"
     xmp:CreatorTool="Voorbeeld"><custom:Extra>Bewaren</custom:Extra></r:Description>
</r:RDF><?xpacket end="w"?>"#;

    #[test]
    fn adds_xmp_and_standard_dates_when_absent() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("metadata.pdf");
        fixture(&path);
        let (original, revision) = load(&path).unwrap();
        let mut metadata = describe(path.clone(), revision.clone(), &original)
            .unwrap()
            .metadata;
        assert!(metadata.xmp.is_none());
        for (key, value) in [
            ("CreationDate", "D:20260101090000Z"),
            ("ModDate", "D:20260201090000+01'00'"),
            ("Creator", "Bronprogramma"),
        ] {
            metadata.fields.push(info::Field {
                key: key.into(),
                kind: info::Kind::Text,
                value: value.into(),
            });
        }
        metadata.xmp = Some(XMP.into());
        save(path.clone(), &revision, metadata, None).unwrap();

        let (reopened, _) = load(&path).unwrap();
        let fields = info::read(&reopened).unwrap();
        let value = |key| {
            fields
                .iter()
                .find(|field| field.key == key)
                .unwrap()
                .value
                .as_str()
        };
        assert_eq!(value("CreationDate"), "D:20260101090000Z");
        assert_eq!(value("ModDate"), "D:20260201090000+01'00'");
        assert_eq!(value("Creator"), "Bronprogramma");
        assert!(xmp::read(&reopened).unwrap().unwrap().contains("Bewaren"));
    }

    #[test]
    fn updates_compressed_utf16_xmp_and_preserves_info() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("xmp.pdf");
        fixture(&path);
        let (mut original, _) = load(&path).unwrap();
        let bytes = [255, 254]
            .into_iter()
            .chain(XMP.encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        let mut stream = Stream::new(
            dictionary! { "Type" => "Metadata", "Subtype" => "XML" },
            bytes,
        );
        stream.compress().unwrap();
        let id = original.add_object(stream);
        original.catalog_mut().unwrap().set("Metadata", id);
        original.save(&path).unwrap();

        let (original, revision) = load(&path).unwrap();
        let mut metadata = describe(path.clone(), revision.clone(), &original)
            .unwrap()
            .metadata;
        let xml = metadata.xmp.take().unwrap();
        assert!(xml.contains("UTF-8"));

        metadata.xmp = Some("<invalid".into());
        assert!(save(path.clone(), &revision, metadata, None).is_err());
        assert_eq!(fingerprint(&fs::read(&path).unwrap()), revision);

        let mut metadata = describe(path.clone(), revision.clone(), &original)
            .unwrap()
            .metadata;
        metadata.xmp = Some(xml.replace("Voorbeeld", "Bewerkt"));
        save(path.clone(), &revision, metadata, None).unwrap();
        let (reopened, _) = load(&path).unwrap();
        let xml = xmp::read(&reopened).unwrap().unwrap();
        assert!(xml.contains("Bewerkt"));
        assert!(xml.contains("<custom:Extra>Bewaren</custom:Extra>"));
        assert_eq!(info::read(&reopened).unwrap().len(), 3);
    }
}

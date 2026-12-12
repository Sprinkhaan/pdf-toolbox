use lopdf::{Document, Object, ObjectId};
use std::collections::BTreeSet;

const INHERITED: [&[u8]; 4] = [b"Resources", b"MediaBox", b"CropBox", b"Rotate"];

pub(super) fn reorder(document: &mut Document, order: &[u32]) -> Result<bool, String> {
    let pages: Vec<_> = document.page_iter().collect();
    if order.len() != pages.len() {
        return Err("De volgorde moet elke pagina precies één keer bevatten.".into());
    }
    let mut used = BTreeSet::new();
    let mut sorted = Vec::with_capacity(pages.len());
    for &number in order {
        let page = number
            .checked_sub(1)
            .and_then(|index| pages.get(index as usize))
            .filter(|&&id| used.insert(id))
            .ok_or("De volgorde moet elke pagina precies één keer bevatten.")?;
        sorted.push(*page);
    }
    if sorted == pages {
        return Ok(false);
    }

    let tree = document
        .catalog()
        .and_then(|catalog| catalog.get(b"Pages"))
        .and_then(Object::as_reference)
        .map_err(page_error)?;

    for &id in &pages {
        let mut attributes = Vec::new();
        let mut visited = BTreeSet::new();
        let mut parent_id = id;

        // A page moving to the root needs the properties inherited from its old branch.
        while parent_id != tree {
            if !visited.insert(parent_id) {
                return Err("De PDF bevat een verwijzingslus in de paginaboom.".into());
            }
            let parent = dictionary(document, parent_id)?;
            for key in INHERITED {
                if attributes.iter().any(|(stored, _)| *stored == key) {
                    continue;
                }
                if parent
                    .get_deref(key, document)
                    .is_ok_and(|value| !matches!(value, Object::Null))
                {
                    attributes.push((key, parent.get(key).map_err(page_error)?.clone()));
                }
            }
            parent_id = parent
                .get(b"Parent")
                .and_then(Object::as_reference)
                .map_err(page_error)?;
        }

        let page = document
            .get_object_mut(id)
            .and_then(Object::as_dict_mut)
            .map_err(page_error)?;
        page.set("Parent", tree);
        for (key, value) in attributes {
            page.set(key, value);
        }
    }

    let root = document
        .get_object_mut(tree)
        .and_then(Object::as_dict_mut)
        .map_err(page_error)?;
    root.set(
        "Kids",
        sorted
            .into_iter()
            .map(Object::Reference)
            .collect::<Vec<_>>(),
    );
    root.set("Count", pages.len() as i64);
    Ok(true)
}

fn dictionary(document: &Document, id: ObjectId) -> Result<&lopdf::Dictionary, String> {
    document
        .get_object(id)
        .and_then(Object::as_dict)
        .map_err(page_error)
}

fn page_error(error: lopdf::Error) -> String {
    format!("De paginaboom van deze PDF kan niet worden bijgewerkt. {error}")
}

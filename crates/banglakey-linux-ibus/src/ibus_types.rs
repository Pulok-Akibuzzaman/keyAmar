//! GVariant-compatible IBus D-Bus serializable wrappers (`IBusText`, `IBusAttrList`,
//! `IBusLookupTable`) built on `zbus::zvariant`.

use std::collections::HashMap;
use zbus::zvariant::{OwnedValue, StructureBuilder, Value};

fn empty_attr_list_value() -> Value<'static> {
    let attrs: Vec<Value<'static>> = Vec::new();
    let empty_map: HashMap<String, Value<'static>> = HashMap::new();
    let structure = StructureBuilder::new()
        .add_field("IBusAttrList")
        .add_field(empty_map)
        .add_field(attrs)
        .build()
        .expect("valid IBusAttrList structure");
    Value::from(structure)
}

fn ibus_text_value(text: &str) -> Value<'static> {
    let empty_map: HashMap<String, Value<'static>> = HashMap::new();
    let structure = StructureBuilder::new()
        .add_field("IBusText")
        .add_field(empty_map)
        .add_field(text.to_owned())
        .add_field(empty_attr_list_value())
        .build()
        .expect("valid IBusText structure");
    Value::from(structure)
}

/// Builds a serialized `IBusText` variant (`(sa{sv}sv)`) for `CommitText` / `UpdatePreeditText`.
pub fn ibus_text(text: &str) -> OwnedValue {
    ibus_text_value(text)
        .try_to_owned()
        .expect("owned IBusText")
}

/// Builds a serialized `IBusLookupTable` variant for IBus's native candidate popup.
pub fn ibus_lookup_table(candidates: &[String], page_size: u32, cursor_pos: u32) -> OwnedValue {
    let empty_map: HashMap<String, Value<'static>> = HashMap::new();
    let candidate_vals: Vec<Value<'static>> = candidates.iter().map(|w| ibus_text_value(w)).collect();
    let labels: Vec<Value<'static>> = (1..=candidates.len())
        .map(|idx| ibus_text_value(&format!("{idx}.")))
        .collect();

    let structure = StructureBuilder::new()
        .add_field("IBusLookupTable")
        .add_field(empty_map)
        .add_field(page_size)
        .add_field(cursor_pos)
        .add_field(true) // cursor_visible
        .add_field(true) // round
        .add_field(0i32) // orientation: 0 = horizontal/system default
        .add_field(candidate_vals)
        .add_field(labels)
        .build()
        .expect("valid IBusLookupTable structure");

    Value::from(structure)
        .try_to_owned()
        .expect("owned IBusLookupTable")
}

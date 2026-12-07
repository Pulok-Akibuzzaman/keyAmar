//! GVariant-compatible IBus D-Bus serializable wrappers (`IBusText`, `IBusAttrList`,
//! `IBusLookupTable`, `IBusProperty`, `IBusPropList`) built on `zbus::zvariant`.

use std::collections::HashMap;
use zbus::{OwnedVariant, Structure, Variant};

/// IBus property types from `<ibusproperty.h>`.
#[allow(dead_code)]
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IBusPropType {
    Normal = 0,
    Toggle = 1,
    Radio = 2,
    Menu = 3,
    Separator = 4,
}

/// IBus property states from `<ibusproperty.h>`.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IBusPropState {
    Unchecked = 0,
    Checked = 1,
}

/// High-level descriptor used to construct serialized `IBusProperty` items.
#[derive(Debug, Clone)]
pub struct IBusPropertySpec {
    pub key: String,
    pub prop_type: IBusPropType,
    pub label: String,
    pub icon: String,
    pub tooltip: String,
    pub sensitive: bool,
    pub visible: bool,
    pub state: IBusPropState,
    pub symbol: String,
    pub sub_props: Vec<IBusPropertySpec>,
}

impl IBusPropertySpec {
    pub fn toggle(key: &str, label: &str, tooltip: &str, checked: bool) -> Self {
        Self {
            key: key.to_string(),
            prop_type: IBusPropType::Toggle,
            label: label.to_string(),
            icon: String::new(),
            tooltip: tooltip.to_string(),
            sensitive: true,
            visible: true,
            state: if checked {
                IBusPropState::Checked
            } else {
                IBusPropState::Unchecked
            },
            symbol: String::new(),
            sub_props: Vec::new(),
        }
    }

    pub fn radio(key: &str, label: &str, tooltip: &str, checked: bool) -> Self {
        Self {
            key: key.to_string(),
            prop_type: IBusPropType::Radio,
            label: label.to_string(),
            icon: String::new(),
            tooltip: tooltip.to_string(),
            sensitive: true,
            visible: true,
            state: if checked {
                IBusPropState::Checked
            } else {
                IBusPropState::Unchecked
            },
            symbol: String::new(),
            sub_props: Vec::new(),
        }
    }

    pub fn menu(
        key: &str,
        label: &str,
        symbol: &str,
        tooltip: &str,
        sub_props: Vec<IBusPropertySpec>,
    ) -> Self {
        Self {
            key: key.to_string(),
            prop_type: IBusPropType::Menu,
            label: label.to_string(),
            icon: String::new(),
            tooltip: tooltip.to_string(),
            sensitive: true,
            visible: true,
            state: IBusPropState::Unchecked,
            symbol: symbol.to_string(),
            sub_props,
        }
    }

    pub fn separator() -> Self {
        Self {
            key: String::new(),
            prop_type: IBusPropType::Separator,
            label: String::new(),
            icon: String::new(),
            tooltip: String::new(),
            sensitive: true,
            visible: true,
            state: IBusPropState::Unchecked,
            symbol: String::new(),
            sub_props: Vec::new(),
        }
    }
}

fn empty_attr_list_value() -> Variant<'static> {
    let attrs: Vec<Variant<'static>> = Vec::new();
    let empty_map: HashMap<String, Variant<'static>> = HashMap::new();
    let structure = Structure::builder()
        .add_field("IBusAttrList")
        .add_field(empty_map)
        .add_field(attrs)
        .build()
        .expect("valid IBusAttrList structure");
    Variant::from(structure)
}

fn ibus_text_value(text: &str) -> Variant<'static> {
    let empty_map: HashMap<String, Variant<'static>> = HashMap::new();
    let structure = Structure::builder()
        .add_field("IBusText")
        .add_field(empty_map)
        .add_field(text.to_owned())
        .add_field(empty_attr_list_value())
        .build()
        .expect("valid IBusText structure");
    Variant::from(structure)
}

fn ibus_prop_list_value(props: &[IBusPropertySpec]) -> Variant<'static> {
    let empty_map: HashMap<String, Variant<'static>> = HashMap::new();
    let prop_vals: Vec<Variant<'static>> = props.iter().map(ibus_property_value).collect();
    let structure = Structure::builder()
        .add_field("IBusPropList")
        .add_field(empty_map)
        .add_field(prop_vals)
        .build()
        .expect("valid IBusPropList structure");
    Variant::from(structure)
}

fn ibus_property_value(spec: &IBusPropertySpec) -> Variant<'static> {
    let empty_map: HashMap<String, Variant<'static>> = HashMap::new();
    let structure = Structure::builder()
        .add_field("IBusProperty")
        .add_field(empty_map)
        .add_field(spec.key.clone())
        .add_field(spec.prop_type as u32)
        .add_field(ibus_text_value(&spec.label))
        .add_field(spec.icon.clone())
        .add_field(ibus_text_value(&spec.tooltip))
        .add_field(spec.sensitive)
        .add_field(spec.visible)
        .add_field(spec.state as u32)
        .add_field(ibus_prop_list_value(&spec.sub_props))
        .add_field(ibus_text_value(&spec.symbol))
        .build()
        .expect("valid IBusProperty structure");
    Variant::from(structure)
}

/// Builds a serialized `IBusText` variant (`(sa{sv}sv)`) for `CommitText` / `UpdatePreeditText` / `UpdateAuxiliaryText`.
pub fn ibus_text(text: &str) -> OwnedVariant {
    ibus_text_value(text)
        .try_to_owned()
        .expect("owned IBusText")
}

/// Builds a serialized `IBusLookupTable` variant for IBus's native candidate popup.
pub fn ibus_lookup_table(
    candidates: &[String],
    page_size: u32,
    cursor_pos: u32,
    orientation: i32,
    show_labels: bool,
) -> OwnedVariant {
    let empty_map: HashMap<String, Variant<'static>> = HashMap::new();
    let candidate_vals: Vec<Variant<'static>> = candidates.iter().map(|w| ibus_text_value(w)).collect();
    let labels: Vec<Variant<'static>> = (1..=candidates.len())
        .map(|idx| {
            if show_labels {
                ibus_text_value(&format!("{idx}."))
            } else {
                ibus_text_value("")
            }
        })
        .collect();

    let structure = Structure::builder()
        .add_field("IBusLookupTable")
        .add_field(empty_map)
        .add_field(page_size)
        .add_field(cursor_pos)
        .add_field(true) // cursor_visible
        .add_field(true) // round
        .add_field(orientation) // 0 = horizontal, 1 = vertical
        .add_field(candidate_vals)
        .add_field(labels)
        .build()
        .expect("valid IBusLookupTable structure");

    Variant::from(structure)
        .try_to_owned()
        .expect("owned IBusLookupTable")
}

/// Builds a serialized `IBusPropList` variant for `RegisterProperties`.
pub fn ibus_prop_list(props: &[IBusPropertySpec]) -> OwnedVariant {
    ibus_prop_list_value(props)
        .try_to_owned()
        .expect("owned IBusPropList")
}

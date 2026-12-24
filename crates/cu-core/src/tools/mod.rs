// SPDX-License-Identifier: LicenseRef-Proprietary

//! The frozen 21-tool catalog, alias map, tag-order dispatch and pseudo-tools.
//!
//! Each tool owns its typed arguments and input schema. Schemas carry the
//! artifact's properties, enums, defaults and bounds, and omit description
//! prose because the committed artifact's prose is unverified (`F-5`).

use std::borrow::Cow;

use serde::de::{DeserializeOwned, DeserializeSeed, MapAccess};
use serde_json::{Map, Value};

/// The main window layer accepted by window listing and observation.
pub(crate) const MAIN_WINDOW_LAYER: i32 = 0;

/// The exclusive minimum window side length in points.
pub(crate) const MIN_WINDOW_SIDE_POINTS: f64 = 1.0;

struct BorrowedMapAccess<'a> {
    iter: serde_json::map::Iter<'a>,
    value: Option<&'a Value>,
}

impl<'de> MapAccess<'de> for BorrowedMapAccess<'de> {
    type Error = serde_json::Error;

    fn next_key_seed<K>(&mut self, seed: K) -> Result<Option<K::Value>, Self::Error>
    where
        K: DeserializeSeed<'de>,
    {
        let Some((key, value)) = self.iter.next() else {
            return Ok(None);
        };
        self.value = Some(value);
        seed.deserialize(serde::de::value::BorrowedStrDeserializer::<serde_json::Error>::new(key))
            .map(Some)
    }

    fn next_value_seed<V>(&mut self, seed: V) -> Result<V::Value, Self::Error>
    where
        V: DeserializeSeed<'de>,
    {
        let value = self
            .value
            .take()
            .ok_or_else(|| serde::de::Error::custom("missing map value"))?;
        seed.deserialize(value)
    }
}

/// Return `arguments` with every alias key renamed to its canonical name.
///
/// Borrow `arguments` unchanged when it has no alias key, so the common path
/// avoids deep-cloning every value.
pub(crate) fn normalise_arguments(arguments: &Map<String, Value>) -> Cow<'_, Map<String, Value>> {
    if !has_alias_key(arguments) {
        return Cow::Borrowed(arguments);
    }
    let mut normalised = arguments.clone();
    alias::normalise(&mut normalised);
    Cow::Owned(normalised)
}

fn has_alias_key(arguments: &Map<String, Value>) -> bool {
    alias::ALIASES
        .iter()
        .any(|(_, aliases)| aliases.iter().any(|alias| arguments.contains_key(*alias)))
}

/// Decode a typed argument struct from a borrowed JSON object.
///
/// Alias keys are normalised before decode, and a canonical value wins over
/// an alias.
///
/// # Errors
///
/// Return [`serde_json::Error`] when the object does not match `T`.
pub(crate) fn decode_arguments<T>(arguments: &Map<String, Value>) -> Result<T, serde_json::Error>
where
    T: DeserializeOwned,
{
    let normalised = normalise_arguments(arguments);
    let access = BorrowedMapAccess {
        iter: normalised.iter(),
        value: None,
    };
    T::deserialize(serde::de::value::MapAccessDeserializer::new(access))
}

pub mod activate_window;
pub mod alias;
pub mod click;
pub mod control_panel;
pub mod debug_tap;
pub mod descriptions;
pub mod drag;
pub mod drag_paths;
pub mod get_app_state;
pub mod get_window;
pub mod get_window_state;
pub mod launch_app;
pub mod list_apps;
pub mod list_windows;
pub mod paste;
pub mod press_key;
pub mod registry;
pub mod resolve;
pub mod scroll;
pub mod secondary_action;
pub mod select_text;
pub mod set_value;
pub mod system_state;
pub mod type_text;

#[cfg(test)]
mod tests;

type SchemaEntry = (&'static str, fn() -> Value);

/// The tool name and schema function pairs in [`registry::TAG_ORDER`] order.
const SCHEMAS: [SchemaEntry; 21] = [
    ("list_apps", list_apps::schema),
    ("list_windows", list_windows::schema),
    ("get_window", get_window::schema),
    ("launch_app", launch_app::schema),
    ("get_app_state", get_app_state::schema),
    ("get_window_state", get_window_state::schema),
    ("activate_window", activate_window::schema),
    ("click", click::schema),
    ("type_text", type_text::schema),
    ("press_key", press_key::schema),
    ("scroll", scroll::schema),
    ("set_value", set_value::schema),
    ("perform_secondary_action", secondary_action::schema),
    ("select_text", select_text::schema),
    ("drag", drag::schema),
    ("paste", paste::schema),
    ("drag_paths", drag_paths::schema),
    ("debug_tap", debug_tap::schema),
    ("subscribe_system_state", system_state::subscribe_schema),
    ("get_system_state", system_state::get_schema),
    ("unsubscribe_system_state", system_state::unsubscribe_schema),
];

/// Return the input schema for one of the 21 tools, or `None` when unknown.
#[must_use]
pub fn schema_for(name: &str) -> Option<Value> {
    SCHEMAS
        .iter()
        .find(|(tool, _)| *tool == name)
        .map(|(_, schema)| schema())
}

/// Return the live `tools/list` description for one of the 21 tools.
#[must_use]
pub fn description_for(name: &str) -> Option<&'static str> {
    descriptions::lookup(name)
}

/// Return every catalog schema in tag order.
#[must_use]
pub fn all_schemas() -> Vec<(&'static str, Value)> {
    SCHEMAS
        .iter()
        .map(|(name, schema)| (*name, schema()))
        .collect()
}

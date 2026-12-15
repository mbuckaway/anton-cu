// SPDX-License-Identifier: LicenseRef-Proprietary

//! Attribute semantics for the accessibility node reader.

use cu_core::platform::NodeAttrs;

const ROLE_ATTRIBUTE: &str = "AXRole";
const SUBROLE_ATTRIBUTE: &str = "AXSubrole";
const TITLE_ATTRIBUTE: &str = "AXTitle";
const VALUE_ATTRIBUTE: &str = "AXValue";
const DESCRIPTION_ATTRIBUTE: &str = "AXDescription";
const HELP_ATTRIBUTE: &str = "AXHelp";
const URL_ATTRIBUTE: &str = "AXURL";
const IDENTIFIER_ATTRIBUTE: &str = "AXIdentifier";
const ENABLED_ATTRIBUTE: &str = "AXEnabled";
const FOCUSED_ATTRIBUTE: &str = "AXFocused";
const POSITION_ATTRIBUTE: &str = "AXPosition";
const SIZE_ATTRIBUTE: &str = "AXSize";
const FRAME_ATTRIBUTE: &str = "AXFrame";

/// The full-screen attribute name, read only for `AXWindow` nodes.
pub const FULLSCREEN_ATTRIBUTE: &str = "AXFullScreen";

/// The eight string attribute names in the recovered order.
pub const STRING_ATTRIBUTE_NAMES: [&str; 8] = [
    ROLE_ATTRIBUTE,
    SUBROLE_ATTRIBUTE,
    TITLE_ATTRIBUTE,
    VALUE_ATTRIBUTE,
    DESCRIPTION_ATTRIBUTE,
    HELP_ATTRIBUTE,
    URL_ATTRIBUTE,
    IDENTIFIER_ATTRIBUTE,
];

/// The boolean attribute names read only as `CFBoolean`.
pub const BOOLEAN_ATTRIBUTE_NAMES: [&str; 2] = [ENABLED_ATTRIBUTE, FOCUSED_ATTRIBUTE];

/// The geometry attribute names read only from matching `AXValue` types.
pub const GEOMETRY_ATTRIBUTE_NAMES: [&str; 3] =
    [POSITION_ATTRIBUTE, SIZE_ATTRIBUTE, FRAME_ATTRIBUTE];

/// The window role value that enables the full-screen attribute.
pub const AX_WINDOW_ROLE: &str = "AXWindow";

/// The `AXValue` type code for an `AXError` payload.
pub const AX_VALUE_TYPE_ERROR: u8 = 5;

/// The bulk attribute names in one table.
pub const BULK_ATTRIBUTE_NAMES: [&str; 14] = [
    ROLE_ATTRIBUTE,
    SUBROLE_ATTRIBUTE,
    TITLE_ATTRIBUTE,
    VALUE_ATTRIBUTE,
    DESCRIPTION_ATTRIBUTE,
    HELP_ATTRIBUTE,
    URL_ATTRIBUTE,
    IDENTIFIER_ATTRIBUTE,
    ENABLED_ATTRIBUTE,
    FOCUSED_ATTRIBUTE,
    POSITION_ATTRIBUTE,
    SIZE_ATTRIBUTE,
    FRAME_ATTRIBUTE,
    FULLSCREEN_ATTRIBUTE,
];

/// Hold one raw accessibility attribute value after platform decoding.
#[derive(Debug, Clone, PartialEq)]
pub enum RawValue {
    /// A CFString or bridged string value.
    String(String),
    /// A CFURL string value.
    Url(String),
    /// A CFBoolean value.
    Bool(bool),
    /// An `AXValue` of type `kAXValueCGPointType` (1).
    Point([f64; 2]),
    /// An `AXValue` of type `kAXValueCGSizeType` (2).
    Size([f64; 2]),
    /// An `AXValue` of type `kAXValueCGRectType` (3).
    Rect([f64; 4]),
    /// An `AXValue` of type `kAXValueTypeAXError` (5) with its AX error code.
    AxError(i32),
    /// Any other CF type, ignored by the attribute readers.
    Other,
}

/// Map an attribute name to its decoded value.
///
/// Known attribute names use a fixed slot each, so a per-node map allocates no
/// key strings. Unknown names stay in a sorted list and keep their own text.
#[derive(Debug, Clone, PartialEq)]
pub struct AttributeMap {
    known: [Option<RawValue>; BULK_ATTRIBUTE_NAMES.len()],
    extra: Vec<(String, RawValue)>,
}

impl AttributeMap {
    /// Create an empty attribute map.
    #[must_use]
    pub fn new() -> Self {
        Self {
            known: std::array::from_fn(|_| None),
            extra: Vec::new(),
        }
    }

    /// Insert one attribute value and return the previous value for that name.
    pub fn insert(&mut self, name: impl AsRef<str>, value: RawValue) -> Option<RawValue> {
        let name = name.as_ref();
        if let Some(slot) = known_attribute_index(name).and_then(|index| self.known.get_mut(index))
        {
            return slot.replace(value);
        }
        if let Some((_, existing)) = self.extra.iter_mut().find(|(key, _)| key == name) {
            return Some(std::mem::replace(existing, value));
        }
        self.extra.push((name.to_owned(), value));
        self.extra.sort_by(|left, right| left.0.cmp(&right.0));
        None
    }

    /// Return the value stored for `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&RawValue> {
        if let Some(value) = known_attribute_index(name)
            .and_then(|index| self.known.get(index))
            .and_then(Option::as_ref)
        {
            return Some(value);
        }
        self.extra
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    }
}

impl Default for AttributeMap {
    fn default() -> Self {
        Self::new()
    }
}

fn known_attribute_index(name: &str) -> Option<usize> {
    BULK_ATTRIBUTE_NAMES.iter().position(|known| *known == name)
}

fn string_value(value: &RawValue) -> Option<String> {
    match value {
        RawValue::String(text) => Some(text.clone()),
        RawValue::Bool(flag) => Some(if *flag { "true" } else { "false" }.to_owned()),
        _ => None,
    }
}

fn url_value(value: &RawValue) -> Option<String> {
    match value {
        RawValue::String(text) | RawValue::Url(text) => Some(text.clone()),
        _ => None,
    }
}

fn bool_value(value: &RawValue) -> Option<bool> {
    match value {
        RawValue::Bool(flag) => Some(*flag),
        _ => None,
    }
}

fn point_value(value: &RawValue) -> Option<[f64; 2]> {
    match value {
        RawValue::Point(pair) => Some(*pair),
        _ => None,
    }
}

fn size_value(value: &RawValue) -> Option<[f64; 2]> {
    match value {
        RawValue::Size(pair) => Some(*pair),
        _ => None,
    }
}

fn rect_value(value: &RawValue) -> Option<[f64; 4]> {
    match value {
        RawValue::Rect(rect) => Some(*rect),
        _ => None,
    }
}

fn string_attribute(attributes: &AttributeMap, name: &str) -> Option<String> {
    attributes.get(name).and_then(string_value)
}

fn bool_attribute(attributes: &AttributeMap, name: &str) -> Option<bool> {
    attributes.get(name).and_then(bool_value)
}

/// Build the node attributes from a bulk attribute map.
///
/// The eight strings map independently. The booleans accept only
/// [`RawValue::Bool`]; geometry accepts only the matching `AXValue` type, and
/// `AXFrame` fills a missing position or size. `AXFullScreen` applies only when
/// the role is exactly `AXWindow`.
#[must_use]
pub fn build_node_attrs(
    attributes: &AttributeMap,
    focused_by_identity: Option<bool>,
    actions: Vec<String>,
) -> NodeAttrs {
    let role = string_attribute(attributes, ROLE_ATTRIBUTE);
    let subrole = string_attribute(attributes, SUBROLE_ATTRIBUTE);
    let title = string_attribute(attributes, TITLE_ATTRIBUTE);
    let value = string_attribute(attributes, VALUE_ATTRIBUTE);
    let description = string_attribute(attributes, DESCRIPTION_ATTRIBUTE);
    let help = string_attribute(attributes, HELP_ATTRIBUTE);
    let url = attributes.get(URL_ATTRIBUTE).and_then(url_value);
    let identifier = string_attribute(attributes, IDENTIFIER_ATTRIBUTE);
    let enabled = bool_attribute(attributes, ENABLED_ATTRIBUTE);
    let focused = match focused_by_identity {
        Some(matches) => Some(matches),
        None => bool_attribute(attributes, FOCUSED_ATTRIBUTE),
    };
    let mut position = attributes.get(POSITION_ATTRIBUTE).and_then(point_value);
    let mut size = attributes.get(SIZE_ATTRIBUTE).and_then(size_value);
    if position.is_none() || size.is_none() {
        if let Some(rect) = attributes.get(FRAME_ATTRIBUTE).and_then(rect_value) {
            if position.is_none() {
                position = Some([rect[0], rect[1]]);
            }
            if size.is_none() {
                size = Some([rect[2], rect[3]]);
            }
        }
    }
    let fullscreen = if role.as_deref() == Some(AX_WINDOW_ROLE) {
        bool_attribute(attributes, FULLSCREEN_ATTRIBUTE)
    } else {
        None
    };
    NodeAttrs {
        role,
        subrole,
        title,
        value,
        description,
        help,
        url,
        identifier,
        enabled,
        focused,
        position,
        size,
        actions,
        fullscreen,
    }
}

#[cfg(test)]
mod tests;

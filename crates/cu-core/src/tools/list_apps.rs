// SPDX-License-Identifier: LicenseRef-Proprietary

//! The `list_apps` tool arguments, schema and bespoke result envelope.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::platform::{AppEntry, ProcessAndWindows};

/// The pinned refusal for a non-boolean `running_only` argument.
pub const ERROR_RUNNING_ONLY: &str = "bad args: running_only must be a boolean";

/// The refusal for a non-boolean `include_usage` argument.
pub const ERROR_INCLUDE_USAGE: &str = "bad args: include_usage must be a boolean";

/// The refusal for a non-boolean `sort_by_usage` argument.
pub const ERROR_SORT_BY_USAGE: &str = "bad args: sort_by_usage must be a boolean";

/// The decoded arguments of `list_apps`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Args {
    /// List only running targetable apps; default false.
    pub running_only: bool,
    /// Include read-only usage metadata; default false.
    pub include_usage: bool,
    /// Sort by usage descending, then last-used date; default false.
    pub sort_by_usage: bool,
}

/// Report one `list_apps` decode failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgsError {
    /// `running_only` is not a boolean.
    RunningOnly,
    /// `include_usage` is not a boolean.
    IncludeUsage,
    /// `sort_by_usage` is not a boolean.
    SortByUsage,
}

impl ArgsError {
    /// Return the exact pinned failure text.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::RunningOnly => ERROR_RUNNING_ONLY,
            Self::IncludeUsage => ERROR_INCLUDE_USAGE,
            Self::SortByUsage => ERROR_SORT_BY_USAGE,
        }
    }
}

impl std::fmt::Display for ArgsError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.message())
    }
}

impl std::error::Error for ArgsError {}

impl From<ArgsError> for String {
    fn from(error: ArgsError) -> Self {
        error.to_string()
    }
}

impl Args {
    /// Decode the arguments from a JSON object.
    ///
    /// # Errors
    ///
    /// Return [`ArgsError`] when a known flag is not a boolean.
    pub fn from_arguments(arguments: &Map<String, Value>) -> std::result::Result<Self, ArgsError> {
        let arguments = crate::tools::normalise_arguments(arguments);
        Ok(Self {
            running_only: optional_bool(&arguments, "running_only", ArgsError::RunningOnly)?,
            include_usage: optional_bool(&arguments, "include_usage", ArgsError::IncludeUsage)?,
            sort_by_usage: optional_bool(&arguments, "sort_by_usage", ArgsError::SortByUsage)?,
        })
    }
}

fn optional_bool(
    arguments: &Map<String, Value>,
    key: &str,
    error: ArgsError,
) -> std::result::Result<bool, ArgsError> {
    match arguments.get(key) {
        None => Ok(false),
        Some(Value::Bool(value)) => Ok(*value),
        Some(_) => Err(error),
    }
}

/// The bespoke `list_apps` result envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Result {
    /// Whether the call succeeded.
    pub ok: bool,
    /// The listed applications.
    pub apps: Vec<AppEntry>,
    /// The failure text; omitted on success.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Result {
    /// Build the success envelope.
    #[must_use]
    pub fn success(apps: Vec<AppEntry>) -> Self {
        Self {
            ok: true,
            apps,
            error: None,
        }
    }

    /// Build the failure envelope with an empty app list.
    #[must_use]
    pub fn failure(error: impl Into<String>) -> Self {
        Self {
            ok: false,
            apps: Vec::new(),
            error: Some(error.into()),
        }
    }

    /// Convert the envelope to a JSON value.
    #[must_use]
    pub fn into_value(self) -> Value {
        match self.error {
            Some(error) => json!({
                "ok": self.ok,
                "apps": self.apps,
                "error": error,
            }),
            None => json!({
                "ok": self.ok,
                "apps": self.apps,
            }),
        }
    }
}

/// Run the argument-bounded app listing over the platform seam.
#[must_use]
pub fn run(apps: &impl ProcessAndWindows, args: &Args) -> Result {
    match apps.list_apps(args.running_only) {
        Ok(entries) => Result::success(entries),
        Err(error) => Result::failure(error.to_string()),
    }
}

/// Return the `list_apps` input schema without description prose.
#[must_use]
pub fn schema() -> Value {
    json!({
        "properties": {
            "running_only": {"type": "boolean", "default": false},
            "include_usage": {"type": "boolean", "default": false},
            "sort_by_usage": {"type": "boolean", "default": false}
        },
        "type": "object"
    })
}

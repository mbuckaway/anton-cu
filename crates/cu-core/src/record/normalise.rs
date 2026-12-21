// SPDX-License-Identifier: LicenseRef-Proprietary

//! The per-session event normaliser and keyboard reducer (RT77).
//!
//! [`EventNormalizer`] keeps one session of normalisation state and returns a
//! [`NormalizerDecision`] for each ingested event. It suppresses repeated keys,
//! duplicate clicks and text inputs, ineffective noise clicks, duplicate
//! navigation and repeated selection emissions. Every window and radius comes
//! from [`NormalizerOptions`], whose defaults carry the U-37 fixture values.
//!
//! [`KeyboardReducer`] coalesces printable key runs into one
//! `keyboard.text_input` event; [`KeyboardReducer::flush`] emits the pending
//! event exactly once and maps the Swift nil return to `None`. The Swift
//! `KeyboardReducer.Options` type maps to [`KeyboardReducerOptions`], the
//! Swift `KeyboardReducer.Output` enum maps to [`KeyboardReducerOutput`], and
//! [`KeyboardReducer::key_down`] borrows its target, app and window context.

use std::fmt;

use super::event::{EventApp, EventKind, EventSource, EventWindow, RecordedEvent, TargetIdentity};

/// Hold the normaliser windows and radius recovered from the U-37 fixture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizerOptions {
    /// The repeated-key suppression window in milliseconds.
    pub repeated_key_window_ms: i64,
    /// The duplicate-click suppression window in milliseconds.
    pub duplicate_click_window_ms: i64,
    /// The duplicate text-input suppression window in milliseconds.
    pub duplicate_input_window_ms: i64,
    /// The click-chain window in milliseconds.
    pub multi_click_chain_window_ms: i64,
    /// The ineffective-click radius in screen pixels.
    pub ineffective_click_radius_px: f64,
    /// The ineffective-click suppression window in milliseconds.
    pub ineffective_click_window_ms: i64,
    /// The duplicate-navigation suppression window in milliseconds.
    pub duplicate_navigation_window_ms: i64,
}

impl Default for NormalizerOptions {
    fn default() -> Self {
        Self {
            repeated_key_window_ms: 300,
            duplicate_click_window_ms: 400,
            duplicate_input_window_ms: 750,
            multi_click_chain_window_ms: 5000,
            ineffective_click_radius_px: 24.0,
            ineffective_click_window_ms: 1500,
            duplicate_navigation_window_ms: 1000,
        }
    }
}

/// Name why the normaliser suppressed one event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SuppressionReason {
    /// A repeated key-down arrived inside the repeated-key window.
    RepeatedKey,
    /// A click repeated the same click target inside the duplicate window.
    DuplicateClick,
    /// A text input repeated the same value inside the duplicate window.
    DuplicateInput,
    /// A noise click repeated an ineffective click inside the radius and window.
    IneffectiveClick,
    /// A navigation repeated the same URL inside the duplicate window.
    DuplicateNavigation,
    /// A selection change repeated the last selection emission.
    SelectionReemission,
}

impl SuppressionReason {
    /// Return the exact map key stored in `session.json`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RepeatedKey => "repeated_key",
            Self::DuplicateClick => "duplicate_click",
            Self::DuplicateInput => "duplicate_input",
            Self::IneffectiveClick => "ineffective_click",
            Self::DuplicateNavigation => "duplicate_navigation",
            Self::SelectionReemission => "selection_reemission",
        }
    }
}

impl fmt::Display for SuppressionReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Report whether the normaliser recorded or suppressed one event.
#[derive(Debug, Clone, PartialEq)]
pub enum NormalizerDecision {
    /// Record the event in the session event list.
    Record(Box<RecordedEvent>),
    /// Suppress the event for the stated reason.
    Suppress {
        /// The typed suppression reason.
        reason: SuppressionReason,
    },
}

#[derive(Debug, Clone, PartialEq)]
struct CaptureScope {
    target: Option<TargetIdentity>,
    app: Option<EventApp>,
    window: Option<EventWindow>,
}

impl CaptureScope {
    fn of(event: &RecordedEvent) -> Self {
        Self {
            target: event.target.clone(),
            app: event.app.clone(),
            window: event.window.clone(),
        }
    }
}

#[derive(Debug, Clone)]
struct KeyOccurrence {
    key: String,
    scope: CaptureScope,
    timestamp_ms: i64,
}

#[derive(Debug, Clone)]
struct ClickOccurrence {
    button: Option<String>,
    x: Option<f64>,
    y: Option<f64>,
    scope: CaptureScope,
    timestamp_ms: i64,
    chain_count: u32,
}

impl ClickOccurrence {
    fn from_event(event: &RecordedEvent, scope: CaptureScope, chain_count: u32) -> Self {
        Self {
            button: event.mouse_button.clone(),
            x: event.x,
            y: event.y,
            scope,
            timestamp_ms: event.timestamp_ms,
            chain_count,
        }
    }

    fn matches(&self, event: &RecordedEvent, scope: &CaptureScope) -> bool {
        self.button == event.mouse_button
            && self.x == event.x
            && self.y == event.y
            && &self.scope == scope
    }
}

enum ClickOutcome {
    Duplicate,
    Chain(u32),
    New,
}

#[derive(Debug, Clone)]
struct IneffectiveOccurrence {
    app: Option<EventApp>,
    window: Option<EventWindow>,
    x: f64,
    y: f64,
    timestamp_ms: i64,
}

impl IneffectiveOccurrence {
    fn distance_squared_to(&self, x: f64, y: f64) -> f64 {
        let dx = self.x - x;
        let dy = self.y - y;
        dx * dx + dy * dy
    }
}

#[derive(Debug, Clone)]
struct InputOccurrence {
    value: String,
    scope: CaptureScope,
    timestamp_ms: i64,
}

#[derive(Debug, Clone)]
struct NavigationOccurrence {
    url: String,
    scope: CaptureScope,
    timestamp_ms: i64,
}

#[derive(Debug, Clone)]
struct ItemsSelectionOccurrence {
    scope: CaptureScope,
    items: Vec<String>,
}

#[derive(Debug, Clone)]
struct ValuedSelectionOccurrence {
    scope: CaptureScope,
    value: String,
}

/// Normalise one recording session and suppress repeated or ineffective events.
#[derive(Debug, Clone)]
pub struct EventNormalizer {
    options: NormalizerOptions,
    events: Vec<RecordedEvent>,
    last_key: Option<KeyOccurrence>,
    last_click: Option<ClickOccurrence>,
    last_ineffective: Option<IneffectiveOccurrence>,
    last_input: Option<InputOccurrence>,
    last_navigation: Option<NavigationOccurrence>,
    last_items_selection: Option<ItemsSelectionOccurrence>,
    last_valued_selection: Option<ValuedSelectionOccurrence>,
}

impl EventNormalizer {
    /// Create a per-session normaliser with the given options.
    #[must_use]
    pub fn new(options: NormalizerOptions) -> Self {
        Self {
            options,
            events: Vec::new(),
            last_key: None,
            last_click: None,
            last_ineffective: None,
            last_input: None,
            last_navigation: None,
            last_items_selection: None,
            last_valued_selection: None,
        }
    }

    /// Return the configured normaliser options.
    #[must_use]
    pub fn options(&self) -> NormalizerOptions {
        self.options
    }

    /// Return the recorded events in ingest order.
    #[must_use]
    pub fn events(&self) -> &[RecordedEvent] {
        &self.events
    }

    /// Ingest one event and return the record-or-suppress decision.
    pub fn ingest(&mut self, mut event: RecordedEvent) -> NormalizerDecision {
        if let Some(reason) = self.check_repeated_key(&event) {
            return NormalizerDecision::Suppress { reason };
        }
        if let Some(reason) = self.check_ineffective_click(&event) {
            return NormalizerDecision::Suppress { reason };
        }
        if let Some(reason) = self.check_click(&mut event) {
            return NormalizerDecision::Suppress { reason };
        }
        if let Some(reason) = self.check_duplicate_input(&event) {
            return NormalizerDecision::Suppress { reason };
        }
        if let Some(reason) = self.check_duplicate_navigation(&event) {
            return NormalizerDecision::Suppress { reason };
        }
        if let Some(reason) = self.check_selection(&event) {
            return NormalizerDecision::Suppress { reason };
        }
        let recorded = event.clone();
        self.events.push(event);
        NormalizerDecision::Record(Box::new(recorded))
    }

    fn check_repeated_key(&mut self, event: &RecordedEvent) -> Option<SuppressionReason> {
        if event.kind != EventKind::KeyDown {
            return None;
        }
        let key = event.key.as_deref()?;
        let scope = CaptureScope::of(event);
        let suppressed = self.last_key.as_ref().is_some_and(|previous| {
            previous.key.as_str() == key
                && previous.scope == scope
                && elapsed_within_window(
                    previous.timestamp_ms,
                    event.timestamp_ms,
                    self.options.repeated_key_window_ms,
                )
        });
        self.last_key = Some(KeyOccurrence {
            key: key.to_owned(),
            scope,
            timestamp_ms: event.timestamp_ms,
        });
        suppressed.then_some(SuppressionReason::RepeatedKey)
    }

    fn check_ineffective_click(&mut self, event: &RecordedEvent) -> Option<SuppressionReason> {
        if !matches!(
            event.kind,
            EventKind::MouseClick | EventKind::MouseDoubleClick
        ) || !event.noise
        {
            return None;
        }
        let x = event.x?;
        let y = event.y?;
        let current = IneffectiveOccurrence {
            app: event.app.clone(),
            window: event.window.clone(),
            x,
            y,
            timestamp_ms: event.timestamp_ms,
        };
        let radius = self.options.ineffective_click_radius_px;
        let suppressed = self.last_ineffective.as_ref().is_some_and(|last| {
            last.app == current.app
                && last.window == current.window
                && elapsed_within_window(
                    last.timestamp_ms,
                    current.timestamp_ms,
                    self.options.ineffective_click_window_ms,
                )
                && last.distance_squared_to(x, y) <= radius * radius
        });
        self.last_ineffective = Some(current);
        suppressed.then_some(SuppressionReason::IneffectiveClick)
    }

    fn check_click(&mut self, event: &mut RecordedEvent) -> Option<SuppressionReason> {
        if !matches!(
            event.kind,
            EventKind::MouseClick | EventKind::MouseDoubleClick
        ) {
            return None;
        }
        let scope = CaptureScope::of(event);
        let outcome = match self.last_click.as_ref() {
            Some(last) if last.matches(event, &scope) => {
                if elapsed_within_window(
                    last.timestamp_ms,
                    event.timestamp_ms,
                    self.options.duplicate_click_window_ms,
                ) {
                    ClickOutcome::Duplicate
                } else if elapsed_within_window(
                    last.timestamp_ms,
                    event.timestamp_ms,
                    self.options.multi_click_chain_window_ms,
                ) {
                    ClickOutcome::Chain(last.chain_count.saturating_add(1))
                } else {
                    ClickOutcome::New
                }
            }
            _ => ClickOutcome::New,
        };
        match outcome {
            ClickOutcome::Duplicate => Some(SuppressionReason::DuplicateClick),
            ClickOutcome::Chain(count) => {
                event.click_count = Some(i64::from(count));
                self.last_click = Some(ClickOccurrence::from_event(event, scope, count));
                None
            }
            ClickOutcome::New => {
                let count = 1;
                event.click_count = Some(i64::from(count));
                self.last_click = Some(ClickOccurrence::from_event(event, scope, count));
                None
            }
        }
    }

    fn check_duplicate_input(&mut self, event: &RecordedEvent) -> Option<SuppressionReason> {
        if event.kind != EventKind::KeyboardTextInput {
            return None;
        }
        let value = event.value.as_deref()?;
        let scope = CaptureScope::of(event);
        let suppressed = self.last_input.as_ref().is_some_and(|last| {
            last.value.as_str() == value
                && last.scope == scope
                && elapsed_within_window(
                    last.timestamp_ms,
                    event.timestamp_ms,
                    self.options.duplicate_input_window_ms,
                )
        });
        if suppressed {
            return Some(SuppressionReason::DuplicateInput);
        }
        self.last_input = Some(InputOccurrence {
            value: value.to_owned(),
            scope,
            timestamp_ms: event.timestamp_ms,
        });
        None
    }

    fn check_duplicate_navigation(&mut self, event: &RecordedEvent) -> Option<SuppressionReason> {
        if event.kind != EventKind::Navigation {
            return None;
        }
        let url = navigation_url(event)?;
        let scope = CaptureScope::of(event);
        let suppressed = self.last_navigation.as_ref().is_some_and(|last| {
            last.url == url
                && last.scope == scope
                && elapsed_within_window(
                    last.timestamp_ms,
                    event.timestamp_ms,
                    self.options.duplicate_navigation_window_ms,
                )
        });
        if suppressed {
            return Some(SuppressionReason::DuplicateNavigation);
        }
        self.last_navigation = Some(NavigationOccurrence {
            url: url.to_owned(),
            scope,
            timestamp_ms: event.timestamp_ms,
        });
        None
    }

    fn check_selection(&mut self, event: &RecordedEvent) -> Option<SuppressionReason> {
        if event.kind != EventKind::SelectionChanged {
            return None;
        }
        let scope = CaptureScope::of(event);
        if let Some(items) = &event.selected_items {
            if let Some(last) = &self.last_items_selection {
                if last.scope == scope && last.items == *items {
                    return Some(SuppressionReason::SelectionReemission);
                }
            }
            self.last_items_selection = Some(ItemsSelectionOccurrence {
                scope,
                items: items.clone(),
            });
            return None;
        }
        if let Some(value) = &event.value {
            if let Some(last) = &self.last_valued_selection {
                if last.scope == scope && last.value == *value {
                    return Some(SuppressionReason::SelectionReemission);
                }
            }
            self.last_valued_selection = Some(ValuedSelectionOccurrence {
                scope,
                value: value.clone(),
            });
            return None;
        }
        None
    }
}

fn navigation_url(event: &RecordedEvent) -> Option<&str> {
    event.url.as_deref().or_else(|| {
        event
            .window
            .as_ref()
            .and_then(|window| window.url.as_deref())
    })
}

fn elapsed_within_window(previous_ms: i64, current_ms: i64, window_ms: i64) -> bool {
    let elapsed = current_ms.saturating_sub(previous_ms);
    (0..=window_ms).contains(&elapsed)
}

/// Hold the keyboard reducer coalescing options recovered from the U-37 fixture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyboardReducerOptions {
    /// The printable text coalescing window in milliseconds.
    pub text_input_coalesce_ms: i64,
}

impl Default for KeyboardReducerOptions {
    fn default() -> Self {
        Self {
            text_input_coalesce_ms: 1200,
        }
    }
}

/// Report what one key press produced in the keyboard reducer.
#[derive(Debug, Clone, PartialEq)]
pub enum KeyboardReducerOutput {
    /// The key press is buffered in the pending printable run.
    Buffered,
    /// The key press emitted these events in order.
    Emit(Vec<RecordedEvent>),
}

#[derive(Clone, Copy)]
struct KeyPress<'a> {
    key: &'a str,
    printable: Option<&'a str>,
    modifiers: &'a [String],
    timestamp_ms: i64,
    target: Option<&'a TargetIdentity>,
    app: Option<&'a EventApp>,
    window: Option<&'a EventWindow>,
    secure: bool,
}

/// Coalesce printable key runs and build keyboard events.
#[derive(Debug, Clone)]
pub struct KeyboardReducer {
    options: KeyboardReducerOptions,
    pending_text: String,
    pending_start_ms: i64,
    pending_last_ms: i64,
    pending_target: Option<TargetIdentity>,
    pending_app: Option<EventApp>,
    pending_window: Option<EventWindow>,
    pending_secure: bool,
}

impl KeyboardReducer {
    /// Create a keyboard reducer with the given options.
    #[must_use]
    pub fn new(options: KeyboardReducerOptions) -> Self {
        Self {
            options,
            pending_text: String::new(),
            pending_start_ms: 0,
            pending_last_ms: 0,
            pending_target: None,
            pending_app: None,
            pending_window: None,
            pending_secure: false,
        }
    }

    /// Return the configured reducer options.
    #[must_use]
    pub fn options(&self) -> KeyboardReducerOptions {
        self.options
    }

    /// Handle one key-down and return the emitted events or the buffered state.
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the recovered KeyboardReducer.keyDown signature from RT77"
    )]
    pub fn key_down(
        &mut self,
        key: &str,
        printable: Option<&str>,
        modifiers: &[String],
        timestamp_ms: i64,
        target: Option<&TargetIdentity>,
        app: Option<&EventApp>,
        window: Option<&EventWindow>,
        secure: bool,
    ) -> KeyboardReducerOutput {
        let press = KeyPress {
            key,
            printable,
            modifiers,
            timestamp_ms,
            target,
            app,
            window,
            secure,
        };
        let coalescing = match press.printable {
            Some(text) if !text.is_empty() && !has_shortcut_modifier(press.modifiers) => Some(text),
            _ => None,
        };
        if let Some(text) = coalescing {
            return self.accumulate_text(text, &press);
        }
        let mut emitted = Vec::new();
        if let Some(flushed) = self.flush() {
            emitted.push(flushed);
        }
        emitted.push(immediate_event(&press));
        KeyboardReducerOutput::Emit(emitted)
    }

    /// Emit the pending printable run exactly once and clear it.
    pub fn flush(&mut self) -> Option<RecordedEvent> {
        if self.pending_text.is_empty() {
            return None;
        }
        let text = std::mem::take(&mut self.pending_text);
        let mut event = RecordedEvent::new(
            EventKind::KeyboardTextInput,
            EventSource::EventTap,
            self.pending_start_ms,
        );
        event.value = Some(text);
        event.target = self.pending_target.take();
        event.app = self.pending_app.take();
        event.window = self.pending_window.take();
        event.secure_input = Some(self.pending_secure);
        self.pending_start_ms = 0;
        self.pending_last_ms = 0;
        self.pending_secure = false;
        Some(event)
    }

    /// Format `key` with `modifiers` as a shortcut equivalent.
    #[must_use]
    pub fn key_equivalent(key: &str, modifiers: &[String]) -> Option<String> {
        if key.is_empty() || modifiers.is_empty() {
            return None;
        }
        Some(format!("{}+{key}", modifiers.join("+")))
    }

    fn accumulate_text(&mut self, text: &str, press: &KeyPress<'_>) -> KeyboardReducerOutput {
        let continuing = !self.pending_text.is_empty()
            && self.pending_secure == press.secure
            && self.pending_target.as_ref() == press.target
            && self.pending_app.as_ref() == press.app
            && self.pending_window.as_ref() == press.window
            && elapsed_within_window(
                self.pending_last_ms,
                press.timestamp_ms,
                self.options.text_input_coalesce_ms,
            );
        if continuing {
            self.pending_text.push_str(text);
            self.pending_last_ms = press.timestamp_ms;
            return KeyboardReducerOutput::Buffered;
        }
        let flushed = self.flush();
        self.pending_text = text.to_owned();
        self.pending_start_ms = press.timestamp_ms;
        self.pending_last_ms = press.timestamp_ms;
        self.pending_target = press.target.cloned();
        self.pending_app = press.app.cloned();
        self.pending_window = press.window.cloned();
        self.pending_secure = press.secure;
        match flushed {
            Some(event) => KeyboardReducerOutput::Emit(vec![event]),
            None => KeyboardReducerOutput::Buffered,
        }
    }
}

fn has_shortcut_modifier(modifiers: &[String]) -> bool {
    modifiers
        .iter()
        .any(|modifier| !modifier.eq_ignore_ascii_case("shift"))
}

fn immediate_event(press: &KeyPress<'_>) -> RecordedEvent {
    let equivalent = KeyboardReducer::key_equivalent(press.key, press.modifiers);
    let kind = if equivalent.is_none() && press.key == "Return" {
        EventKind::KeyboardSubmit
    } else {
        EventKind::KeyboardShortcut
    };
    let mut event = RecordedEvent::new(kind, EventSource::EventTap, press.timestamp_ms);
    event.key = Some(equivalent.unwrap_or_else(|| press.key.to_owned()));
    event.keyboard_modifiers = (!press.modifiers.is_empty()).then(|| press.modifiers.to_vec());
    event.target = press.target.cloned();
    event.app = press.app.cloned();
    event.window = press.window.cloned();
    event.secure_input = Some(press.secure);
    event
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: LicenseRef-Proprietary

//! The three system-state subscription tools' arguments, schemas, registry and results.
//!
//! One subscription is owned by an observation context plus connection. A
//! repeat `subscribe_system_state` reuses the existing `subscription_id` and
//! latest state without starting a second observer. Each distinct target
//! shares one observer across its subscribers, and the observer stops after
//! its last subscriber unsubscribes. Notifications retain only the newest
//! reason and revision — never screen contents or text values.

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvError, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::platform::ProcessAndWindows;
use crate::tools::resolve::resolve_pid;

/// The maximum number of subscriptions held by one registry (`0x10`).
pub const MAX_SUBSCRIPTIONS: usize = 0x10;

/// The maximum number of subscribers sharing one observer (`0x40`).
pub const MAX_OBSERVER_SUBSCRIBERS: usize = 0x40;

/// The decode-failure message for `subscribe_system_state`.
pub const ERROR_INVALID_SUBSCRIPTION_ARGUMENTS: &str =
    "invalid system state subscription arguments";

/// The refusal when an app selector resolves to no running app.
pub const ERROR_NO_TARGET_APP: &str = "no target app for system state subscription";

/// The refusal when the system-state observer cannot be created.
pub const ERROR_OBSERVER_UNAVAILABLE: &str = "system state observer is unavailable";

/// The refusal when a subscription or subscriber capacity gate is reached.
pub const ERROR_SUBSCRIPTION_CAPACITY: &str =
    "system state subscription capacity reached; unsubscribe unused targets";

/// The refusal for a foreign or missing subscription id.
pub const ERROR_SUBSCRIPTION_NOT_FOUND: &str =
    "system state subscription was not found for this client";

/// The decode-failure message for `get_system_state`.
pub const ERROR_GET_REQUIRES_SUBSCRIPTION_ID: &str =
    "get_system_state requires a valid subscription_id";

/// The decode-failure message for `unsubscribe_system_state`.
pub const ERROR_UNSUBSCRIBE_REQUIRES_SUBSCRIPTION_ID: &str =
    "unsubscribe_system_state requires a valid subscription_id";

/// The machine code for a decode failure.
pub const ERROR_CODE_INVALID_ARGUMENTS: &str = "invalid_arguments";

/// The machine code for an unresolved target app.
pub const ERROR_CODE_TARGET_NOT_FOUND: &str = "target_not_found";

/// The machine code for an unavailable observer.
pub const ERROR_CODE_OBSERVER_UNAVAILABLE: &str = "observer_unavailable";

/// The machine code for a reached subscription capacity.
pub const ERROR_CODE_SUBSCRIPTION_CAPACITY: &str = "subscription_capacity";

/// The machine code for a foreign or missing subscription id.
pub const ERROR_CODE_SUBSCRIPTION_NOT_FOUND: &str = "subscription_not_found";

/// The decoded arguments of `subscribe_system_state`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SubscribeArgs {
    /// The optional bundle id or app name.
    pub app: Option<String>,
    /// The optional target process id.
    pub pid: Option<i32>,
}

/// The decoded arguments of `get_system_state`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetArgs {
    /// The required subscription id.
    pub subscription_id: String,
}

/// The decoded arguments of `unsubscribe_system_state`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnsubscribeArgs {
    /// The required subscription id.
    pub subscription_id: String,
}

/// Hold the focus, window, menu/panel and liveness evidence block.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FocusState {
    /// Whether the target app is frontmost.
    pub app_is_frontmost: bool,
    /// Whether accessibility is available.
    pub ax_available: bool,
    /// The focused element role, when known.
    pub focused_element_role: Option<String>,
    /// The focused element subrole, when known.
    pub focused_element_subrole: Option<String>,
    /// The focused window role, when known.
    pub focused_window_role: Option<String>,
    /// The focused window title, when known.
    pub focused_window_title: Option<String>,
    /// Whether a menu is open.
    pub menu_open: bool,
    /// Whether a panel is visible.
    pub panel_visible: bool,
    /// Whether the target process is alive.
    pub process_alive: bool,
    /// The registration issues reported by the observer.
    pub registration_issues: Vec<String>,
    /// The number of windows reported for the target app.
    pub window_count: usize,
}

/// Hold the frontmost application identity.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FrontmostState {
    /// The frontmost app bundle id, when known.
    pub bundle_id: Option<String>,
    /// The frontmost app name, when known.
    pub name: Option<String>,
    /// The frontmost process id, when known.
    pub pid: Option<i32>,
}

/// Hold one latest system-state snapshot.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SystemStateSnapshot {
    /// The focus, window, menu/panel and liveness evidence.
    pub focus: FocusState,
    /// The frontmost application identity.
    pub frontmost: FrontmostState,
    /// The newest reason, overwritten by each update.
    pub latest_reason: Option<String>,
    /// The monotonic observation time in seconds.
    pub observed_at: f64,
    /// The newest revision, overwritten by each update.
    pub revision: u64,
}

/// The snapshot alias used by the tool contract.
pub type State = SystemStateSnapshot;

/// The subscription id type.
pub type SubscriptionId = String;

/// Hold the newest reason and revision a notification retains.
///
/// A notification carries no screen contents, no text values and no history.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SystemStateNotification {
    /// The newest reason, overwritten by each update.
    pub latest_reason: Option<String>,
    /// The newest revision, overwritten by each update.
    pub revision: u64,
}

impl SystemStateNotification {
    /// Build the notification from a snapshot's newest reason and revision.
    #[must_use]
    pub fn from_snapshot(snapshot: &SystemStateSnapshot) -> Self {
        Self {
            latest_reason: snapshot.latest_reason.clone(),
            revision: snapshot.revision,
        }
    }
}

/// Report one typed system-state subscription failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemStateError {
    /// The `subscribe_system_state` arguments did not decode.
    InvalidSubscriptionArguments,
    /// The `get_system_state` arguments lacked a valid subscription id.
    GetRequiresSubscriptionId,
    /// The `unsubscribe_system_state` arguments lacked a valid subscription id.
    UnsubscribeRequiresSubscriptionId,
    /// The supplied app selector resolved to no running app.
    TargetNotFound,
    /// The observer could not be created.
    ObserverUnavailable,
    /// A subscription or subscriber capacity gate was reached.
    SubscriptionCapacity,
    /// The subscription id is unknown or belongs to another owner.
    SubscriptionNotFound,
}

impl SystemStateError {
    /// Return the exact protocol error code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidSubscriptionArguments
            | Self::GetRequiresSubscriptionId
            | Self::UnsubscribeRequiresSubscriptionId => ERROR_CODE_INVALID_ARGUMENTS,
            Self::TargetNotFound => ERROR_CODE_TARGET_NOT_FOUND,
            Self::ObserverUnavailable => ERROR_CODE_OBSERVER_UNAVAILABLE,
            Self::SubscriptionCapacity => ERROR_CODE_SUBSCRIPTION_CAPACITY,
            Self::SubscriptionNotFound => ERROR_CODE_SUBSCRIPTION_NOT_FOUND,
        }
    }

    /// Return the exact protocol failure message.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidSubscriptionArguments => ERROR_INVALID_SUBSCRIPTION_ARGUMENTS,
            Self::GetRequiresSubscriptionId => ERROR_GET_REQUIRES_SUBSCRIPTION_ID,
            Self::UnsubscribeRequiresSubscriptionId => ERROR_UNSUBSCRIBE_REQUIRES_SUBSCRIPTION_ID,
            Self::TargetNotFound => ERROR_NO_TARGET_APP,
            Self::ObserverUnavailable => ERROR_OBSERVER_UNAVAILABLE,
            Self::SubscriptionCapacity => ERROR_SUBSCRIPTION_CAPACITY,
            Self::SubscriptionNotFound => ERROR_SUBSCRIPTION_NOT_FOUND,
        }
    }
}

impl fmt::Display for SystemStateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())
    }
}

impl std::error::Error for SystemStateError {}

/// Hold the five-key `state` snapshot for the tool result.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolResult {
    /// Whether the call succeeded.
    pub ok: bool,
    /// The subscription id, when present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subscription_id: Option<String>,
    /// The latest snapshot, when present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<SystemStateSnapshot>,
    /// The failure text, when present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The failure code, when present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
}

impl ToolResult {
    /// Build a failure result for `error`.
    #[must_use]
    pub fn failure(error: SystemStateError) -> Self {
        Self {
            ok: false,
            subscription_id: None,
            state: None,
            error: Some(error.message().to_owned()),
            error_code: Some(error.code().to_owned()),
        }
    }

    /// Build the `subscribe_system_state` success result.
    #[must_use]
    pub fn subscribe_success(subscription_id: String, state: SystemStateSnapshot) -> Self {
        Self {
            ok: true,
            subscription_id: Some(subscription_id),
            state: Some(state),
            error: None,
            error_code: None,
        }
    }

    /// Build the `unsubscribe_system_state` success result.
    #[must_use]
    pub fn unsubscribe_success(subscription_id: String) -> Self {
        Self {
            ok: true,
            subscription_id: Some(subscription_id),
            state: None,
            error: None,
            error_code: None,
        }
    }

    /// Convert the result to its JSON wire value.
    #[must_use]
    pub fn into_value(self) -> Value {
        let mut map = Map::new();
        map.insert("ok".to_owned(), json!(self.ok));
        if let Some(subscription_id) = self.subscription_id {
            map.insert("subscription_id".to_owned(), json!(subscription_id));
        }
        if let Some(state) = self.state {
            map.insert("state".to_owned(), json!(state));
        }
        if let Some(error) = self.error {
            map.insert("error".to_owned(), json!(error));
        }
        if let Some(error_code) = self.error_code {
            map.insert("error_code".to_owned(), json!(error_code));
        }
        Value::Object(map)
    }
}

/// Identify one subscription owner.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct SubscriptionOwner {
    /// The observation context id.
    pub observation_context: String,
    /// The connection id.
    pub connection_id: String,
}

/// Name the shared observer target.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SystemStateTarget {
    /// Observe frontmost changes only.
    Frontmost,
    /// Observe frontmost changes plus evidence for one target process.
    App {
        /// The target process id.
        pid: i32,
    },
}

/// Receive each newest reason and revision notification.
pub type NotificationCallback = Arc<dyn Fn(SystemStateNotification) + Send + Sync>;

/// Read the latest snapshot and stop a shared system-state observer.
pub trait SystemStateObserver: Send + Sync {
    /// Return the latest snapshot.
    fn snapshot(&self) -> SystemStateSnapshot;

    /// Replace the latest snapshot and notify with only reason and revision.
    fn publish_update(&self, state: SystemStateSnapshot) -> SystemStateNotification;

    /// Stop the observer.
    fn invalidate(&self);
}

/// Lock `mutex`, recovering from a poisoned lock.
fn lock_recovering<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Create one shared observer for a target.
pub trait SystemStateObserverFactory {
    /// Start the observer for `target`, or return `None` when unavailable.
    fn start(&self, target: &SystemStateTarget) -> Option<Arc<dyn SystemStateObserver>>;
}

impl<F> SystemStateObserverFactory for F
where
    F: Fn(&SystemStateTarget) -> Option<Arc<dyn SystemStateObserver>>,
{
    fn start(&self, target: &SystemStateTarget) -> Option<Arc<dyn SystemStateObserver>> {
        self(target)
    }
}

/// Hold one deterministic shared observer with an overwrite-only notification slot.
pub struct SharedSystemStateObserver {
    state: Mutex<SystemStateSnapshot>,
    callback: Mutex<Option<NotificationCallback>>,
    stopped: AtomicBool,
    invalidations: AtomicUsize,
    closed_channels: Arc<AtomicUsize>,
}

impl fmt::Debug for SharedSystemStateObserver {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SharedSystemStateObserver")
            .field("stopped", &self.is_stopped())
            .field("invalidations", &self.invalidation_count())
            .field("closed_channels", &self.closed_channel_count())
            .finish_non_exhaustive()
    }
}

impl SharedSystemStateObserver {
    /// Create an observer whose latest snapshot starts at `state`.
    #[must_use]
    pub fn new(state: SystemStateSnapshot) -> Self {
        Self {
            state: Mutex::new(state),
            callback: Mutex::new(None),
            stopped: AtomicBool::new(false),
            invalidations: AtomicUsize::new(0),
            closed_channels: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Replace the latest snapshot and notify the callback with only reason and revision.
    ///
    /// The callback runs after the state and callback locks are released, so it
    /// can read the observer without a deadlock.
    pub fn apply_update(&self, state: SystemStateSnapshot) -> SystemStateNotification {
        let notification = SystemStateNotification::from_snapshot(&state);
        {
            let mut guard = lock_recovering(&self.state);
            *guard = state;
        }
        let callback = {
            let guard = lock_recovering(&self.callback);
            guard.as_ref().map(Arc::clone)
        };
        if let Some(callback) = callback {
            callback(notification.clone());
        }
        notification
    }

    /// Return the newest reason and revision currently retained.
    #[must_use]
    pub fn latest_notification(&self) -> SystemStateNotification {
        let guard = lock_recovering(&self.state);
        SystemStateNotification::from_snapshot(&guard)
    }

    /// Install the callback that receives each newest reason and revision.
    pub fn set_notification_callback(&self, callback: NotificationCallback) {
        let mut guard = lock_recovering(&self.callback);
        *guard = Some(callback);
    }

    /// Install a bounded channel callback and return the receiver.
    ///
    /// The channel holds one signal only. Each update overwrites the latest
    /// notification slot, so a slow receiver reads the newest reason and
    /// revision instead of an unbounded backlog.
    #[must_use]
    pub fn notification_channel(&self) -> NotificationReceiver {
        let slot: Arc<Mutex<Option<SystemStateNotification>>> = Arc::new(Mutex::new(None));
        let (sender, receiver) = mpsc::sync_channel(1);
        let closed = Arc::new(AtomicBool::new(false));
        let callback_slot = Arc::clone(&slot);
        let callback_closed = Arc::clone(&closed);
        let closed_channels = Arc::clone(&self.closed_channels);
        self.set_notification_callback(Arc::new(move |notification| {
            if callback_closed.load(Ordering::SeqCst) {
                return;
            }
            let mut guard = lock_recovering(&callback_slot);
            *guard = Some(notification);
            drop(guard);
            match sender.try_send(()) {
                Ok(()) => {}
                Err(TrySendError::Full(())) => {}
                Err(TrySendError::Disconnected(())) => {
                    if !callback_closed.swap(true, Ordering::SeqCst) {
                        closed_channels.fetch_add(1, Ordering::SeqCst);
                    }
                }
            }
        }));
        NotificationReceiver {
            slot,
            signal: receiver,
        }
    }

    /// Return true after [`SystemStateObserver::invalidate`] ran.
    #[must_use]
    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    /// Return the number of invalidation transitions.
    #[must_use]
    pub fn invalidation_count(&self) -> usize {
        self.invalidations.load(Ordering::SeqCst)
    }

    /// Return the number of notification channels that lost their receiver.
    #[must_use]
    pub fn closed_channel_count(&self) -> usize {
        self.closed_channels.load(Ordering::SeqCst)
    }
}

impl SystemStateObserver for SharedSystemStateObserver {
    fn snapshot(&self) -> SystemStateSnapshot {
        lock_recovering(&self.state).clone()
    }

    fn publish_update(&self, state: SystemStateSnapshot) -> SystemStateNotification {
        self.apply_update(state)
    }

    fn invalidate(&self) {
        if !self.stopped.swap(true, Ordering::SeqCst) {
            self.invalidations.fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// Receive the newest reason and revision notification from one observer.
#[derive(Debug)]
pub struct NotificationReceiver {
    slot: Arc<Mutex<Option<SystemStateNotification>>>,
    signal: Receiver<()>,
}

impl NotificationReceiver {
    /// Wait for the newest reason and revision notification.
    ///
    /// # Errors
    ///
    /// Return [`RecvError`] when the observer callback has left the channel.
    pub fn recv(&self) -> std::result::Result<SystemStateNotification, RecvError> {
        loop {
            self.signal.recv()?;
            let notification = lock_recovering(&self.slot).take();
            if let Some(notification) = notification {
                return Ok(notification);
            }
        }
    }

    /// Take the newest pending notification without waiting.
    ///
    /// # Errors
    ///
    /// Return [`TryRecvError::Empty`] when no update is pending, or
    /// [`TryRecvError::Disconnected`] when the observer callback has left the
    /// channel.
    pub fn try_recv(&self) -> std::result::Result<SystemStateNotification, TryRecvError> {
        match self.signal.try_recv() {
            Ok(()) => lock_recovering(&self.slot)
                .take()
                .ok_or(TryRecvError::Empty),
            Err(error) => Err(error),
        }
    }
}

/// Apply snapshots from a bounded channel until the channel closes or the
/// observer stops.
///
/// Call [`SystemStateObserver::invalidate`] to stop the loop.
#[must_use = "the observer thread runs until the handle is joined or detached"]
pub fn run_observer_updates(
    observer: Arc<SharedSystemStateObserver>,
    receiver: Receiver<SystemStateSnapshot>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        while !observer.is_stopped() {
            let Ok(state) = receiver.recv() else {
                break;
            };
            observer.apply_update(state);
        }
    })
}

/// Hold one successful subscription outcome.
#[derive(Debug, Clone, PartialEq)]
pub struct SubscribeOutcome {
    /// The minted or reused subscription id.
    pub subscription_id: SubscriptionId,
    /// The latest snapshot at subscribe time.
    pub state: State,
}

/// Hold the cleanup result for one owner's connection teardown.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnerRelease {
    /// The removed subscription ids in sorted order.
    pub removed_subscriptions: Vec<SubscriptionId>,
    /// The number of shared observers stopped by the teardown.
    pub stopped_observers: usize,
}

struct SubscriptionRecord {
    id: SubscriptionId,
    owner: SubscriptionOwner,
    target: SystemStateTarget,
    observer: Arc<dyn SystemStateObserver>,
}

/// Hold subscriptions and their shared observers.
pub struct Registry {
    subscriptions: HashMap<SubscriptionOwner, HashMap<SystemStateTarget, Arc<SubscriptionRecord>>>,
    by_id: HashMap<SubscriptionId, Arc<SubscriptionRecord>>,
    observers: HashMap<SystemStateTarget, Arc<dyn SystemStateObserver>>,
    max_subscriptions: usize,
    max_subscribers: usize,
}

impl fmt::Debug for Registry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Registry")
            .field("subscriptions", &self.subscription_count())
            .field("observers", &self.observers.len())
            .finish()
    }
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

impl Registry {
    /// Create a registry with the recovered capacity immediates.
    #[must_use]
    pub fn new() -> Self {
        Self::with_capacities(MAX_SUBSCRIPTIONS, MAX_OBSERVER_SUBSCRIBERS)
    }

    /// Create a registry with explicit capacities.
    #[must_use]
    pub fn with_capacities(max_subscriptions: usize, max_subscribers: usize) -> Self {
        Self {
            subscriptions: HashMap::new(),
            by_id: HashMap::new(),
            observers: HashMap::new(),
            max_subscriptions,
            max_subscribers,
        }
    }

    /// Return the number of active subscriptions.
    #[must_use]
    pub fn subscription_count(&self) -> usize {
        self.subscriptions
            .values()
            .map(|by_target| by_target.len())
            .sum()
    }

    /// Return the number of running shared observers.
    #[must_use]
    pub fn active_observer_count(&self) -> usize {
        self.observers.len()
    }

    /// Subscribe or idempotently reuse the owner's subscription for `target`.
    ///
    /// The reuse key is the subscription owner plus the resolved target.
    ///
    /// # Errors
    ///
    /// Return [`SystemStateError::SubscriptionCapacity`] when a capacity gate is
    /// reached, [`SystemStateError::TargetNotFound`] when the selector resolves
    /// to no app, and [`SystemStateError::ObserverUnavailable`] when the factory
    /// cannot start an observer.
    pub fn subscribe(
        &mut self,
        owner: &SubscriptionOwner,
        args: &SubscribeArgs,
        apps: &dyn ProcessAndWindows,
        factory: &dyn SystemStateObserverFactory,
    ) -> std::result::Result<SubscribeOutcome, SystemStateError> {
        let target = resolve_target(args, apps)?;
        if let Some(outcome) = self.existing(owner, &target) {
            return Ok(outcome);
        }
        if self.subscription_count() >= self.max_subscriptions {
            return Err(SystemStateError::SubscriptionCapacity);
        }
        let target_subscribers = self
            .subscriptions
            .values()
            .flat_map(HashMap::values)
            .filter(|record| record.target == target)
            .count();
        if target_subscribers >= self.max_subscribers {
            return Err(SystemStateError::SubscriptionCapacity);
        }
        let observer = if let Some(existing) = self.observers.get(&target) {
            Arc::clone(existing)
        } else {
            let started = factory
                .start(&target)
                .ok_or(SystemStateError::ObserverUnavailable)?;
            self.observers.insert(target.clone(), Arc::clone(&started));
            started
        };
        let state = observer.snapshot();
        let id = crate::uds::new_uuid();
        let record = Arc::new(SubscriptionRecord {
            id: id.clone(),
            owner: owner.clone(),
            target: target.clone(),
            observer,
        });
        self.by_id.insert(id.clone(), Arc::clone(&record));
        self.subscriptions
            .entry(owner.clone())
            .or_default()
            .insert(target, record);
        Ok(SubscribeOutcome {
            subscription_id: id,
            state,
        })
    }

    /// Return the existing outcome for `(owner, target)`, when present.
    #[must_use]
    pub fn existing(
        &self,
        owner: &SubscriptionOwner,
        target: &SystemStateTarget,
    ) -> Option<SubscribeOutcome> {
        self.subscriptions
            .get(owner)
            .and_then(|by_target| by_target.get(target))
            .map(|record| SubscribeOutcome {
                subscription_id: record.id.clone(),
                state: record.observer.snapshot(),
            })
    }

    /// Return the latest snapshot for a subscription owned by `owner`.
    ///
    /// # Errors
    ///
    /// Return [`SystemStateError::SubscriptionNotFound`] when the id is missing
    /// or belongs to another owner.
    pub fn get(
        &self,
        owner: &SubscriptionOwner,
        subscription_id: &str,
    ) -> std::result::Result<State, SystemStateError> {
        let Some(record) = self.by_id.get(subscription_id) else {
            return Err(SystemStateError::SubscriptionNotFound);
        };
        if &record.owner != owner {
            return Err(SystemStateError::SubscriptionNotFound);
        }
        Ok(record.observer.snapshot())
    }

    /// Stop a subscription owned by `owner`.
    ///
    /// The shared observer stops after its last subscriber leaves.
    ///
    /// # Errors
    ///
    /// Return [`SystemStateError::SubscriptionNotFound`] when the id is missing
    /// or belongs to another owner.
    pub fn unsubscribe(
        &mut self,
        owner: &SubscriptionOwner,
        subscription_id: &str,
    ) -> std::result::Result<(), SystemStateError> {
        let Some(record) = self.by_id.get(subscription_id).cloned() else {
            return Err(SystemStateError::SubscriptionNotFound);
        };
        if &record.owner != owner {
            return Err(SystemStateError::SubscriptionNotFound);
        }
        self.detach_record(&record);
        Ok(())
    }

    /// Stop every subscription owned by `owner` and return the cleanup record.
    ///
    /// The service calls this on connection teardown. Shared observers stop
    /// after their last subscriber leaves, and foreign owners stay untouched.
    pub fn release_owner(&mut self, owner: &SubscriptionOwner) -> OwnerRelease {
        let mut records: Vec<Arc<SubscriptionRecord>> = self
            .subscriptions
            .get(owner)
            .map(|by_target| by_target.values().cloned().collect())
            .unwrap_or_default();
        records.sort_by(|left, right| left.id.cmp(&right.id));
        let mut release = OwnerRelease::default();
        for record in records {
            if self.detach_record(&record) {
                release.stopped_observers += 1;
            }
            release.removed_subscriptions.push(record.id.clone());
        }
        release
    }

    /// Return the running shared observer for `target`, when present.
    #[must_use]
    pub fn observer(&self, target: &SystemStateTarget) -> Option<Arc<dyn SystemStateObserver>> {
        self.observers.get(target).cloned()
    }

    /// Publish a new snapshot to the shared observer for `target`.
    #[must_use]
    pub fn publish_update(
        &self,
        target: &SystemStateTarget,
        state: SystemStateSnapshot,
    ) -> Option<SystemStateNotification> {
        self.observers
            .get(target)
            .map(|observer| observer.publish_update(state))
    }

    /// Publish a new snapshot through an owned subscription.
    ///
    /// # Errors
    ///
    /// Return [`SystemStateError::SubscriptionNotFound`] when the id is missing
    /// or belongs to another owner.
    pub fn publish_update_for(
        &self,
        owner: &SubscriptionOwner,
        subscription_id: &str,
        state: SystemStateSnapshot,
    ) -> std::result::Result<SystemStateNotification, SystemStateError> {
        let Some(record) = self.by_id.get(subscription_id) else {
            return Err(SystemStateError::SubscriptionNotFound);
        };
        if &record.owner != owner {
            return Err(SystemStateError::SubscriptionNotFound);
        }
        Ok(record.observer.publish_update(state))
    }

    fn detach_record(&mut self, record: &SubscriptionRecord) -> bool {
        self.by_id.remove(&record.id);
        let owner_empty = self
            .subscriptions
            .get_mut(&record.owner)
            .is_some_and(|by_target| {
                by_target.remove(&record.target);
                by_target.is_empty()
            });
        if owner_empty {
            self.subscriptions.remove(&record.owner);
        }
        let remaining = self
            .subscriptions
            .values()
            .flat_map(HashMap::values)
            .filter(|entry| entry.target == record.target)
            .count();
        if remaining == 0 {
            self.observers.remove(&record.target);
            record.observer.invalidate();
            return true;
        }
        false
    }
}

fn resolve_target(
    args: &SubscribeArgs,
    apps: &dyn ProcessAndWindows,
) -> std::result::Result<SystemStateTarget, SystemStateError> {
    match (args.pid, args.app.as_deref()) {
        (None, None) | (None, Some("")) => Ok(SystemStateTarget::Frontmost),
        _ => match resolve_pid(apps, args.pid, args.app.as_deref(), false) {
            Ok(Some(pid)) => Ok(SystemStateTarget::App { pid }),
            Ok(None) | Err(_) => Err(SystemStateError::TargetNotFound),
        },
    }
}

/// Decode `subscribe_system_state` arguments from a JSON object.
///
/// # Errors
///
/// Return [`SystemStateError::InvalidSubscriptionArguments`] when the object
/// does not decode.
pub fn subscribe_from_arguments(
    arguments: &Map<String, Value>,
) -> std::result::Result<SubscribeArgs, SystemStateError> {
    crate::tools::decode_arguments(arguments)
        .map_err(|_| SystemStateError::InvalidSubscriptionArguments)
}

/// Decode `get_system_state` arguments from a JSON object.
///
/// # Errors
///
/// Return [`SystemStateError::GetRequiresSubscriptionId`] when the subscription
/// id is missing, empty or of the wrong type.
pub fn get_from_arguments(
    arguments: &Map<String, Value>,
) -> std::result::Result<GetArgs, SystemStateError> {
    let args: GetArgs = crate::tools::decode_arguments(arguments)
        .map_err(|_| SystemStateError::GetRequiresSubscriptionId)?;
    if args.subscription_id.trim().is_empty() {
        return Err(SystemStateError::GetRequiresSubscriptionId);
    }
    Ok(args)
}

/// Decode `unsubscribe_system_state` arguments from a JSON object.
///
/// # Errors
///
/// Return [`SystemStateError::UnsubscribeRequiresSubscriptionId`] when the
/// subscription id is missing, empty or of the wrong type.
pub fn unsubscribe_from_arguments(
    arguments: &Map<String, Value>,
) -> std::result::Result<UnsubscribeArgs, SystemStateError> {
    let args: UnsubscribeArgs = crate::tools::decode_arguments(arguments)
        .map_err(|_| SystemStateError::UnsubscribeRequiresSubscriptionId)?;
    if args.subscription_id.trim().is_empty() {
        return Err(SystemStateError::UnsubscribeRequiresSubscriptionId);
    }
    Ok(args)
}

/// Subscribe through the registry and return the tool result.
///
/// # Errors
///
/// Return the registry's typed failure.
pub fn subscribe(
    registry: &mut Registry,
    owner: &SubscriptionOwner,
    args: &SubscribeArgs,
    apps: &dyn ProcessAndWindows,
    factory: &dyn SystemStateObserverFactory,
) -> std::result::Result<SubscribeOutcome, SystemStateError> {
    registry.subscribe(owner, args, apps, factory)
}

/// Read the latest snapshot for an owned subscription.
///
/// # Errors
///
/// Return [`SystemStateError::SubscriptionNotFound`] when the id is missing or
/// foreign.
pub fn get(
    registry: &Registry,
    owner: &SubscriptionOwner,
    subscription_id: &str,
) -> std::result::Result<State, SystemStateError> {
    registry.get(owner, subscription_id)
}

/// Stop an owned subscription.
///
/// # Errors
///
/// Return [`SystemStateError::SubscriptionNotFound`] when the id is missing or
/// foreign.
pub fn unsubscribe(
    registry: &mut Registry,
    owner: &SubscriptionOwner,
    subscription_id: &str,
) -> std::result::Result<(), SystemStateError> {
    registry.unsubscribe(owner, subscription_id)
}

/// Handle `subscribe_system_state` arguments and encode the tool result.
#[must_use]
pub fn subscribe_reply(
    registry: &mut Registry,
    owner: &SubscriptionOwner,
    arguments: &Map<String, Value>,
    apps: &dyn ProcessAndWindows,
    factory: &dyn SystemStateObserverFactory,
) -> Value {
    match subscribe_from_arguments(arguments) {
        Err(error) => ToolResult::failure(error).into_value(),
        Ok(args) => match registry.subscribe(owner, &args, apps, factory) {
            Ok(outcome) => {
                ToolResult::subscribe_success(outcome.subscription_id, outcome.state).into_value()
            }
            Err(error) => ToolResult::failure(error).into_value(),
        },
    }
}

/// Handle `get_system_state` arguments and encode the tool result.
#[must_use]
pub fn get_reply(
    registry: &Registry,
    owner: &SubscriptionOwner,
    arguments: &Map<String, Value>,
) -> Value {
    match get_from_arguments(arguments) {
        Err(error) => ToolResult::failure(error).into_value(),
        Ok(args) => match registry.get(owner, &args.subscription_id) {
            Ok(state) => ToolResult::subscribe_success(args.subscription_id, state).into_value(),
            Err(error) => ToolResult::failure(error).into_value(),
        },
    }
}

/// Handle `unsubscribe_system_state` arguments and encode the tool result.
#[must_use]
pub fn unsubscribe_reply(
    registry: &mut Registry,
    owner: &SubscriptionOwner,
    arguments: &Map<String, Value>,
) -> Value {
    match unsubscribe_from_arguments(arguments) {
        Err(error) => ToolResult::failure(error).into_value(),
        Ok(args) => match registry.unsubscribe(owner, &args.subscription_id) {
            Ok(()) => ToolResult::unsubscribe_success(args.subscription_id).into_value(),
            Err(error) => ToolResult::failure(error).into_value(),
        },
    }
}

/// Return the `subscribe_system_state` input schema.
#[must_use]
pub fn subscribe_schema() -> Value {
    json!({
        "properties": {
            "app": {"type": "string"},
            "pid": {"type": "integer"}
        },
        "type": "object"
    })
}

/// Return the `get_system_state` input schema.
#[must_use]
pub fn get_schema() -> Value {
    json!({
        "properties": {
            "subscription_id": {"type": "string"}
        },
        "required": ["subscription_id"],
        "type": "object"
    })
}

/// Return the `unsubscribe_system_state` input schema.
#[must_use]
pub fn unsubscribe_schema() -> Value {
    json!({
        "properties": {
            "subscription_id": {"type": "string"}
        },
        "required": ["subscription_id"],
        "type": "object"
    })
}

#[cfg(test)]
mod tests;

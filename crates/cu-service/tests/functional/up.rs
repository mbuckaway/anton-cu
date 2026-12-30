// SPDX-License-Identifier: MIT

//! `up04_update_state_schemas`: the update state and recovery-journal structs
//! serialize with the keys and phase values pinned by the U-48 fixture
//! (`fixtures/kimicu-0.7.10/update/state-schemas.json`, RT131).

use std::fs;
use std::path::{Path, PathBuf};

use cu_core::update::state::{
    AUTO_UPGRADE_STATUS_FILE, AutoUpgradeStatus, FileIdentity, HelperIdentity, LegacyState,
    RecoveryPhase, UPDATE_RECOVERY_FILE, UPDATE_STATE_FILE, UpdateRecoveryJournal, UpdateState,
};
use serde_json::{Value, json};

fn fixture_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures")
        .join("kimicu-0.7.10")
        .join("update")
        .join("state-schemas.json")
}

fn fixture() -> Result<Value, Box<dyn std::error::Error>> {
    let text = fs::read_to_string(fixture_path())?;
    Ok(serde_json::from_str(&text)?)
}

fn keys_of(value: &Value) -> Vec<String> {
    let mut keys: Vec<String> = value
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default();
    keys.sort();
    keys
}

fn fixture_field_names(fixture: &Value, schema: &str) -> Vec<String> {
    let mut names: Vec<String> = fixture["schemas"][schema]["fields"]
        .as_array()
        .map(|fields| {
            fields
                .iter()
                .filter_map(|field| field["name"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

fn fixture_phase_values(fixture: &Value) -> Vec<String> {
    fixture["schemas"]["update_recovery_journal"]["phase_values"]
        .as_array()
        .map(|values| {
            values
                .iter()
                .filter_map(|value| value.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn up04_update_state_schemas() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the fixture and one value per schema.
    let fixture = fixture()?;
    let state = UpdateState::new("0.2.0", 1_700_000_000.5, Some("github".to_owned()));
    let succeeded = AutoUpgradeStatus::succeeded("ok");
    let failed = AutoUpgradeStatus::failed("disk full");
    let helper = HelperIdentity {
        pid: 42,
        owner_started_at: 1_700_000_000.25,
    };
    let legacy = LegacyState {
        owner_pid: 42,
        owner_started_at: 1_700_000_000.25,
        backup: "/tmp/AntonCU.app.update-backup".to_owned(),
        destination: "/Applications/AntonCU.app".to_owned(),
        phase: RecoveryPhase::NewServicePending,
        target_version: "0.2.0".to_owned(),
    };
    let identity = FileIdentity {
        device: json!(1),
        inode: json!(2),
        birth_seconds: json!(3.0),
        open_runtime_directory: "/Applications/AntonCU.app".to_owned(),
    };
    let journal = UpdateRecoveryJournal {
        owner_pid: 42,
        owner_started_at: 1_700_000_000.0,
        backup: "/tmp/AntonCU.app.update-backup".to_owned(),
        destination: "/Applications/AntonCU.app".to_owned(),
        previous_app: Some("/Applications/AntonCU.app".to_owned()),
        original: Some(identity.clone()),
        candidate: identity,
        phase: RecoveryPhase::BeforeSwap,
    };
    let state_value = serde_json::to_value(&state)?;
    let status_value = serde_json::to_value(&failed)?;
    let succeeded_value = serde_json::to_value(&succeeded)?;
    let journal_value = serde_json::to_value(&journal)?;
    let identity_value = serde_json::to_value(&journal.candidate)?;
    let helper_value = serde_json::to_value(&helper)?;
    let legacy_value = serde_json::to_value(&legacy)?;

    // Act: serialize every phase and read the fixture pins.
    let phase_values: Vec<String> = [
        RecoveryPhase::BeforeSwap,
        RecoveryPhase::NewServicePending,
        RecoveryPhase::RollbackPending,
        RecoveryPhase::Committed,
    ]
    .iter()
    .map(|phase| {
        serde_json::to_value(phase).map(|value| value.as_str().unwrap_or_default().to_owned())
    })
    .collect::<Result<Vec<_>, _>>()?;
    let fixture_state_keys = fixture_field_names(&fixture, "update_state");
    let fixture_status_keys = fixture_field_names(&fixture, "auto_upgrade_status");
    let fixture_journal_keys = fixture_field_names(&fixture, "update_recovery_journal");
    let fixture_identity_keys = fixture_field_names(&fixture, "update_journal_identity");
    let fixture_helper_keys = fixture_field_names(&fixture, "helper_identity");
    let fixture_legacy_keys = fixture_field_names(&fixture, "legacy_update_state");
    let fixture_phases = fixture_phase_values(&fixture);
    let mut status_keys = keys_of(&status_value);
    status_keys.extend(keys_of(&succeeded_value));
    status_keys.sort();
    status_keys.dedup();

    // Assert: all six fixture schemas and their keys are pinned.
    for schema in [
        "update_state",
        "auto_upgrade_status",
        "update_recovery_journal",
        "update_journal_identity",
        "helper_identity",
        "legacy_update_state",
    ] {
        assert!(
            fixture["schemas"].get(schema).is_some(),
            "fixture schema {schema} is missing"
        );
    }
    assert_eq!(
        fixture["schemas"]["helper_identity"]["type"],
        json!("kimi_cu.AutoUpdater.HelperIdentity")
    );
    assert_eq!(
        fixture["schemas"]["legacy_update_state"]["type"],
        json!("kimi_cu.UpdateJournal.LegacyState")
    );
    assert_eq!(
        fixture["schemas"]["update_state"]["file"],
        json!(UPDATE_STATE_FILE)
    );
    assert_eq!(
        fixture["schemas"]["auto_upgrade_status"]["file"],
        json!(AUTO_UPGRADE_STATUS_FILE)
    );
    assert_eq!(
        fixture["schemas"]["update_recovery_journal"]["file"],
        json!(UPDATE_RECOVERY_FILE)
    );
    assert_eq!(keys_of(&state_value), fixture_state_keys);
    assert_eq!(
        keys_of(&state_value),
        vec!["checkedAt", "latestVersion", "sourceID"]
    );
    assert_eq!(status_keys, fixture_status_keys);
    assert_eq!(keys_of(&status_value), vec!["failed"]);
    assert_eq!(status_value, json!({"failed": {"_0": "disk full"}}));
    assert_eq!(succeeded_value, json!({"succeeded": {"_0": "ok"}}));
    assert_eq!(keys_of(&journal_value), fixture_journal_keys);
    assert_eq!(
        keys_of(&journal_value),
        vec![
            "backup",
            "candidate",
            "destination",
            "original",
            "ownerPID",
            "ownerStartedAt",
            "phase",
            "previousApp",
        ]
    );
    assert_eq!(keys_of(&identity_value), fixture_identity_keys);
    assert_eq!(
        keys_of(&identity_value),
        vec!["birthSeconds", "device", "inode", "open-runtime-directory",]
    );
    assert_eq!(keys_of(&helper_value), fixture_helper_keys);
    assert_eq!(keys_of(&helper_value), vec!["ownerStartedAt", "pid"]);
    assert_eq!(
        helper_value,
        json!({"pid": 42, "ownerStartedAt": 1_700_000_000.25})
    );
    assert_eq!(
        serde_json::from_value::<HelperIdentity>(helper_value)?,
        helper
    );
    assert_eq!(keys_of(&legacy_value), fixture_legacy_keys);
    assert_eq!(
        keys_of(&legacy_value),
        vec![
            "backup",
            "destination",
            "ownerPID",
            "ownerStartedAt",
            "phase",
            "targetVersion",
        ]
    );
    assert_eq!(legacy_value["ownerPID"], json!(42));
    assert_eq!(legacy_value["phase"], json!("newServicePending"));
    assert_eq!(legacy_value["targetVersion"], json!("0.2.0"));
    assert_eq!(serde_json::from_value::<LegacyState>(legacy_value)?, legacy);
    assert_eq!(phase_values, fixture_phases);
    assert_eq!(journal_value["phase"], json!("beforeSwap"));
    Ok(())
}

#[test]
fn up10_update_ui_states() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange: the shell update path, the service replies and the copy catalog.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let shell = root.join("apps/AntonCU/Packages/ShellKit/Sources/ShellKit");
    let settings = fs::read_to_string(shell.join("Panel/SettingsView.swift"))?;
    let dashboard = fs::read_to_string(shell.join("Panel/DashboardModel.swift"))?;
    let dashboard_view = fs::read_to_string(shell.join("Panel/DashboardView.swift"))?;
    let surfaces = fs::read_to_string(shell.join("DesignSystem/Components/Surfaces.swift"))?;
    let helper = fs::read_to_string(shell.join("UpdateHelperRunner.swift"))?;
    let admin = fs::read_to_string(root.join("crates/cu-service/src/admin.rs"))?;
    let catalog_text = fs::read_to_string(
        root.join("apps/AntonCU/Sources/AntonCU/Resources/Localizable.xcstrings"),
    )?;
    let catalog: Value = serde_json::from_str(&catalog_text)?;

    // Assert: all six frozen update states render from the service vocabulary.
    for state in [
        "checking",
        "available",
        "verifying",
        "applying",
        "failed",
        "up-to-date",
    ] {
        let key = format!("state.update.{state}");
        assert!(
            catalog["strings"].get(&key).is_some(),
            "missing catalog key {key}"
        );
        assert!(
            settings.contains(&format!("\"{state}\"")),
            "SettingsView does not map update state {state}"
        );
    }
    assert!(settings.contains("state.update.\\(rawValue)"));
    for wire in [
        "\"state\": \"available\"",
        "\"state\": \"up-to-date\"",
        "\"state\": \"failed\"",
    ] {
        assert!(
            admin.contains(wire),
            "service update contract is missing {wire}"
        );
    }

    // Assert: blocked helper outcomes render their frozen sentences.
    for (code, key) in [
        ("update_blocked_recording", "state.update.blocked-recording"),
        ("update_blocked_operation", "state.update.blocked-operation"),
    ] {
        assert!(
            catalog["strings"].get(key).is_some(),
            "missing catalog key {key}"
        );
        assert!(
            settings.contains(&format!("\"{code}\"")),
            "SettingsView does not handle {code}"
        );
        assert!(
            settings.contains(&format!("setBlockedUpdate(\"{key}\")")),
            "SettingsView does not render {key}"
        );
    }
    assert!(dashboard.contains("updateStateKey"));
    assert!(dashboard.contains("updateState.copyKey"));
    assert!(dashboard_view.contains("model.updateStateKey"));

    // Assert: the dashboard footer joins the runtime version and update state.
    let footer_key = "common.footer.version";
    assert!(
        catalog["strings"].get(footer_key).is_some(),
        "missing catalog key {footer_key}"
    );
    assert!(
        dashboard.contains("static let footerVersionKey = \"common.footer.version\""),
        "DashboardModel does not pin the footer version key"
    );
    assert!(
        dashboard.contains("var footerKeys: [String]"),
        "DashboardModel does not expose footerKeys"
    );
    assert!(
        dashboard.contains("[Self.footerVersionKey, updateStateKey]"),
        "DashboardModel footerKeys does not pair the version and update state"
    );
    assert!(
        dashboard_view.contains("version: model.footerVersion"),
        "DashboardView does not render the footer version text"
    );
    assert!(
        dashboard_view.contains("updateKey: model.updateStateKey"),
        "DashboardView does not render the update state in the footer"
    );
    assert!(
        surfaces.contains("Text(verbatim: version)")
            && surfaces.contains("VariantCopyText(key: updateKey)"),
        "PanelFooterBar does not render the version and update-state text"
    );

    // Assert: one settings-check-updates control cycles check, prepare and apply.
    assert!(
        settings.contains("case \"settings-check-updates\":"),
        "SettingsView does not handle the settings-check-updates control"
    );
    assert!(
        settings.contains("ctl(route, \"settings-check-updates\", \"button\", \"button\", \"settings.check-updates\","),
        "SettingsView does not define the settings-check-updates button"
    );
    assert!(
        settings.contains("else if let payload = pendingUpdate {"),
        "SettingsModel does not prepare a cached payload on the second press"
    );
    for token in [
        "if staged {",
        "await checkForUpdate()",
        "await prepareUpdate(payload)",
        "await applyUpdate()",
        "await client.admin(op: \"update.check\", args: nil)",
        "await client.admin(op: \"update.prepare\", args: payload.args)",
        "let outcome = await updateHelper.run()",
    ] {
        assert!(
            settings.contains(token),
            "SettingsModel three-press sequence is missing {token}"
        );
    }

    // Assert: the additive staged:true reply enables the Apply label.
    assert!(
        admin.contains("\"state\": \"available\", \"staged\": true"),
        "service update.prepare reply is missing staged:true"
    );
    assert!(
        settings.contains("reply.value?[\"staged\"]?.bool ?? false"),
        "SettingsModel does not read staged from the update.prepare reply"
    );
    assert!(
        settings.contains("if state == \"available\", stagedNow {"),
        "SettingsModel does not require state available and staged true"
    );
    assert!(
        settings.contains("staged = true"),
        "SettingsModel does not keep the staged flag after update.prepare"
    );
    assert!(
        settings.contains(
            "private var updateButtonVariant: Int {\n        if staged {\n            return 2\n        }\n        if updateState == .failed, pendingUpdate != nil {\n            return 1\n        }\n        return updateState.labelVariant(staged: staged)\n    }"
        ),
        "SettingsModel updateButtonVariant does not map staged to the Apply variant"
    );

    // Assert: the shell update path has no background timer or poll.
    for (name, source) in [
        ("SettingsView.swift", &settings),
        ("DashboardModel.swift", &dashboard),
        ("DashboardView.swift", &dashboard_view),
        ("UpdateHelperRunner.swift", &helper),
    ] {
        for token in ["Timer", "DispatchSourceTimer", "while true", "repeat {"] {
            assert!(
                !source.contains(token),
                "{name} contains timer or poll token {token}"
            );
        }
    }
    Ok(())
}

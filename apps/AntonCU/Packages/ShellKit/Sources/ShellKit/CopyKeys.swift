//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

public enum CopyKeys {
    private static let packed = """
    panel.dashboard panel.security-line panel.computer-apps panel.open-computer-apps panel.browser-connection
    panel.open-browser-bridge panel.safari-mcp panel.safari-mcp-status panel.safari-automation
    panel.check-safari-automation panel.agent-claude panel.toggle-claude panel.agent-codex panel.toggle-codex
    panel.agent-gemini panel.toggle-gemini panel.agent-kimi panel.toggle-kimi panel.open-agent-connections
    panel.restart-safari-dialog panel.dismiss-restart-safari panel.check-safari-restart panel.open-safari
    panel.grant-permissions panel.open-settings panel.check-updates panel.quit computer-apps.title
    computer-apps.desktop-access
    computer-apps.permission-accessibility computer-apps.open-accessibility
    computer-apps.permission-screen-recording computer-apps.open-screen-recording
    computer-apps.permission-input-monitoring computer-apps.permission-full-disk-access
    computer-apps.open-full-disk-access computer-apps.security-line computer-apps.check-updates onboarding.card
    onboarding.guide onboarding.close onboarding.accessibility onboarding.screen-recording
    onboarding.full-disk-access onboarding.settings-toggle onboarding.turned-on onboarding.finish
    browser-bridge.title browser-bridge.state.not-installed browser-bridge.state.verifying
    browser-bridge.state.connected browser-bridge.state.failed browser-bridge.choose-chrome
    browser-bridge.choose-edge browser-bridge.install browser-bridge.safari-support browser-bridge.safari-steps
    browser-bridge.copy-safari browser-bridge.continue browser-bridge.pin browser-bridge.reinstall
    browser-bridge.retry browser-bridge.advanced browser-bridge.address browser-bridge.security-line
    browser-bridge.check-updates agents.title agents.detected agents.none agents.agent-claude agents.agent-codex
    agents.agent-gemini agents.agent-kimi agents.agent-other agents.toggle-claude agents.toggle-codex
    agents.toggle-gemini agents.toggle-kimi agents.rescan agents.copy-command agents.copy-json agents.check-updates
    recording.hud recording.grip recording.timer recording.stop recording.discard recording.cancel-discard
    recording.confirm-discard preview.window preview.close preview.state.waiting preview.state.live
    preview.state.unavailable preview.retry preview.retry-paused preview.paused settings.title
    settings.launch-at-login settings.menu-bar-icon settings.language settings.check-updates settings.update-state
    settings.privacy-telemetry settings.privacy-cloud settings.privacy-loopback settings.provenance
    settings.open-security security.title security.telemetry security.cloud security.loopback security.remote
    security.recording security.permission-accessibility security.permission-screen-recording
    security.permission-input-monitoring security.permission-full-disk-access security.bridge-loopback
    security.bridge-token security.bridge-cloud state.safari-automation.not-verified
    state.safari-automation.checking state.safari-automation.disabled state.safari-automation.enabled
    state.safari-automation.unknown panel.safari-automation.side-effect state.update.checking state.update.available
    state.update.verifying state.update.applying state.update.failed state.update.up-to-date
    state.update.blocked-recording state.update.blocked-operation state.bridge.presentation state.recording.active
    state.recording.discard-confirm state.recording.interrupted state.permission.granted state.permission.missing
    state.permission.needs-action state.permission.not-required state.permission.optional state.agent.absent
    state.agent.equivalent state.agent.conflict panel.agent.badge.enabled state.switch.on state.switch.off
    state.connection.connected state.connection.not-set-up state.capability.included state.capability.opt-in
    state.agent.not-detected state.launch-agent.unregistered panel.safari-mcp-status.a11y
    settings.update-state.a11y recording.timer.a11y
    onboarding.finish.a11y onboarding.settings.a11y panel.subtitle panel.row.computer-apps.subtitle
    panel.row.browser-bridge.subtitle panel.row.safari-mcp.subtitle panel.safari-mcp.note
    panel.section.automatic-connection panel.agent.detail.restart panel.agent.detail.installed
    panel.agent.detail.kimi-session panel.agent.detail.kimi-installed panel.note.send-setup
    panel.section.permissions panel.permissions.title panel.permissions.summary panel.permissions.note
    panel.restart-safari-dialog.body common.footer.version panel.empty.agents computer-apps.subtitle
    computer-apps.desktop-access.subtitle computer-apps.warning.desktop-access computer-apps.section.permissions
    computer-apps.permission.accessibility.subtitle computer-apps.permission.screen-recording.subtitle
    computer-apps.permission.input-monitoring.subtitle computer-apps.permission.full-disk-access.subtitle
    computer-apps.note.full-disk-access computer-apps.section.capabilities computer-apps.capability.observation
    computer-apps.capability.observation.subtitle computer-apps.capability.input
    computer-apps.capability.input.subtitle computer-apps.capability.screenshots
    computer-apps.capability.screenshots.subtitle computer-apps.capability.recording
    computer-apps.capability.recording.subtitle onboarding.subtitle onboarding.accessibility.subtitle
    onboarding.screen-recording.subtitle onboarding.full-disk-access.subtitle onboarding.note.permissions
    onboarding.step-1 onboarding.step-2 onboarding.result.checked onboarding.result.applied onboarding.guide.hint
    onboarding.guide.drag onboarding.guide.status.on onboarding.guide.status.waiting onboarding.caption.card
    onboarding.guide.choose-app onboarding.guide.done onboarding.guide.screen-recording.hint
    onboarding.guide.screen-recording.on onboarding.guide.screen-recording.waiting
    onboarding.caption.guide browser-bridge.subtitle browser-bridge.segment.a11y
    browser-bridge.state.not-installed.body browser-bridge.install.note browser-bridge.safari-support.subtitle
    browser-bridge.safari-support.badge browser-bridge.safari-support.note browser-bridge.safari-support.isolation
    browser-bridge.verify.step browser-bridge.verify.badge browser-bridge.verify.progress.a11y
    browser-bridge.verify.row.download browser-bridge.verify.row.load browser-bridge.verify.row.service
    browser-bridge.verify.row.profile browser-bridge.connected.extension browser-bridge.connected.service
    browser-bridge.connected.auth browser-bridge.connected.summary browser-bridge.failed.title
    browser-bridge.failed.body browser-bridge.section.advanced browser-bridge.address.help agents.subtitle
    agents.segment.a11y agents.section.detected agents.agent-other.subtitle agents.note.restart agents.empty.title
    agents.empty.body agents.section.mcp-setup agents.mcp-setup.intro agents.copy-error agents.mcp-setup.note
    agents.section.kimi agents.kimi.body agents.kimi.note recording.hud.a11y recording.consent.title
    recording.consent.body recording.consent.limit recording.consent.filters recording.discard-confirm.body
    preview.state.a11y preview.waiting preview.unavailable preview.paused.body preview.card.title preview.card.body
    preview.card.stack settings.subtitle settings.proposal.tag settings.proposal.note settings.section.general
    settings.section.updates settings.section.privacy settings.section.about settings.launch-at-login.subtitle
    settings.menu-bar-icon.title settings.menu-bar-icon.subtitle settings.menu-bar-icon.value
    settings.menu-bar-icon.a11y settings.language.title settings.language.subtitle settings.language.value
    settings.language.a11y settings.updates.note settings.updates.row settings.updates.verify-note
    settings.privacy.telemetry.subtitle settings.privacy.cloud.subtitle settings.privacy.loopback.subtitle
    settings.privacy.security.subtitle settings.privacy.security.a11y settings.about.build security.subtitle
    security.proposal.note security.section.posture security.all-local.title security.all-local.body
    security.section.permissions security.section.bridge security.badge.yes
    security.permission.accessibility.subtitle security.permission.screen-recording.subtitle
    security.permission.input-monitoring.subtitle security.permission.full-disk-access.subtitle
    security.bridge.not-built agents.count apps.count error.approval_required error.cancelled error.conflict
    error.deadline_exceeded error.desktop_access_denied error.disconnected error.invalid_request
    error.safari_restart_required error.unauthorized error.unexpected error.webdriver_plist_denied
    """

    public static let all: [String] = packed.split(whereSeparator: \.isWhitespace).map(String.init)
}

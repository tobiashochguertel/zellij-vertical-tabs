//! Integration tests: drive the plugin state through the same event and pipe
//! transitions the zellij host uses. Host functions are no-op stubs on
//! non-wasm targets, so permission requests and tab switches are safely
//! ignored here.

use std::collections::BTreeMap;

use zellij_tile::prelude::*;
use zellij_vertical_tabs_and_panes::*;

fn tab(position: usize, name: &str, active: bool) -> TabInfo {
    TabInfo {
        position,
        name: name.to_string(),
        active,
        ..Default::default()
    }
}

fn pipe(name: &str, payload: Option<String>) -> PipeMessage {
    PipeMessage::new(PipeSource::Keybind, name, &payload, &None, false)
}

fn pane(id: u32, title: &str, is_plugin: bool, is_focused: bool) -> PaneInfo {
    PaneInfo {
        id,
        title: title.to_string(),
        is_plugin,
        is_focused,
        ..Default::default()
    }
}

fn manifest_with(position: usize, panes: Vec<PaneInfo>) -> PaneManifest {
    let mut manifest = PaneManifest::default();
    manifest.panes.insert(position, panes);
    manifest
}

/// load() applies configuration values to the style config.
#[test]
fn load_applies_configuration() {
    let mut s = State::default();
    let mut config = BTreeMap::new();
    config.insert("format".into(), "{index} {name}".to_string());
    config.insert("show_panes".into(), "false".to_string());
    config.insert("show_plugin_panes".into(), "yes".to_string());
    config.insert("max_name_length".into(), "7".to_string());
    config.insert("start_index".into(), "0".to_string());
    config.insert("border_char".into(), "|".to_string());
    config.insert("unknown_option".into(), "ignored".to_string());

    s.load(config);

    assert_eq!(s.style.format, "{index} {name}");
    assert!(!s.style.show_panes);
    assert!(s.style.show_plugin_panes);
    assert_eq!(s.style.max_name_length, 7);
    assert_eq!(s.style.start_index, 0);
    assert_eq!(s.style.border, "|");
}

/// The full startup handshake: events queue while permissions are
/// pending, then get replayed when the host grants them.
#[test]
fn startup_flow_buffers_then_processes_events() {
    let mut s = State::default();
    s.load(BTreeMap::new());
    assert!(!s.permissions_granted);

    // host sends updates before answering the permission request
    assert!(!s.update(Event::TabUpdate(vec![tab(0, "a", true)])));
    assert!(!s.update(Event::ModeUpdate(ModeInfo::default())));
    assert_eq!(s.pending_events.len(), 2);

    let rendered = s.update(Event::PermissionRequestResult(PermissionStatus::Granted));
    assert!(rendered);
    assert_eq!(s.tabs.len(), 1);
    assert_eq!(s.active_tab_idx, 1);
}

/// Denied permissions leave the plugin buffering events forever.
#[test]
fn denied_permissions_keep_buffering() {
    let mut s = State::default();
    assert!(!s.update(Event::PermissionRequestResult(PermissionStatus::Denied)));
    assert!(!s.permissions_granted);
    assert!(!s.update(Event::TabUpdate(vec![tab(0, "a", true)])));
    assert_eq!(s.pending_events.len(), 1);
}

/// An activity pipe payload becomes a rendered-row source tied to the
/// tab whose focused pane it names.
#[test]
fn activity_pipe_feeds_tab_rows() {
    let mut s = State::default();
    s.update(Event::PermissionRequestResult(PermissionStatus::Granted));
    s.update(Event::SessionUpdate(
        vec![SessionInfo {
            name: "sess".into(),
            is_current_session: true,
            ..Default::default()
        }],
        vec![],
    ));
    s.update(Event::TabUpdate(vec![tab(0, "work", true)]));

    let payload =
        r#"{"zsession":"sess","name":"work","todos":[{"status":"pending","text":"ship it"}]}"#;
    assert!(s.pipe(pipe("activity", Some(payload.into()))));
    assert_eq!(s.activity.len(), 1);
    assert!(s.activity.contains_key("sess\u{1}work"));
}

/// Mouse clicks resolve through row_targets when populated.
#[test]
fn left_click_uses_row_targets() {
    let mut s = State::default();
    s.update(Event::PermissionRequestResult(PermissionStatus::Granted));
    s.update(Event::TabUpdate(vec![
        tab(0, "a", true),
        tab(1, "b", false),
    ]));

    // simulate a rendered frame: row 1 targets tab 2
    s.row_targets = vec![None, Some(RowTarget::Tab(2))];
    // host switch_tab_to is a no-op natively; the point is no panic
    // and no state corruption when a pane target is hit
    s.update(Event::Mouse(Mouse::LeftClick(1, 0)));
    s.update(Event::Mouse(Mouse::LeftClick(0, 0))); // None -> fallback path
}

fn shared_context(slot_id: Option<SlotId>, client_id: Option<ClientId>) -> EventContext {
    EventContext { slot_id, client_id }
}

fn shared_slot(id: SlotId, configuration: BTreeMap<String, String>) -> Slot {
    Slot {
        id,
        kind: SlotKind::Pane,
        configuration,
    }
}

#[test]
fn shared_startup_buffers_and_replays_events_with_client_context() {
    let mut s = SharedState::default();
    s.client_connected(1);
    let context = shared_context(None, Some(1));

    assert_eq!(
        s.update(Event::TabUpdate(vec![tab(0, "a", true)]), context),
        RenderResponse::Nothing
    );
    assert_eq!(s.pending_events.len(), 1);

    let rendered = s.update(
        Event::PermissionRequestResult(PermissionStatus::Granted),
        shared_context(None, None),
    );

    assert_eq!(rendered, RenderResponse::Client(1));
    assert!(s.permissions_granted);
    assert!(s.pending_events.is_empty());
    assert_eq!(s.clients.get(&1).map(|state| state.tabs.len()), Some(1));
}

#[test]
fn shared_client_seed_preserves_state_across_disconnect_and_reconnect() {
    let mut s = SharedState::default();
    s.client_connected(1);
    s.update(
        Event::PermissionRequestResult(PermissionStatus::Granted),
        shared_context(None, None),
    );
    let context = shared_context(None, Some(1));
    s.update(Event::TabUpdate(vec![tab(0, "work", true)]), context);
    s.update(
        Event::PaneUpdate(manifest_with(0, vec![pane(7, "vim", false, true)])),
        context,
    );

    s.client_disconnected(1);
    s.client_connected(2);

    let reconnected = s.clients.get(&2).expect("reconnected client missing");
    assert_eq!(reconnected.tabs.len(), 1);
    assert_eq!(reconnected.active_tab_idx, 1);
    assert_eq!(reconnected.get_focused_pane_id(0), Some(7));
}

#[test]
fn shared_slot_configuration_is_applied_per_slot() {
    let mut s = SharedState::default();
    let mut configuration = BTreeMap::new();
    configuration.insert("max_name_length".into(), "7".into());
    configuration.insert("show_panes".into(), "false".into());

    s.slot_added(shared_slot(42, configuration));

    let slot = s.slots.get(&42).expect("slot missing");
    assert_eq!(slot.style.max_name_length, 7);
    assert!(!slot.style.show_panes);
    assert!(!slot.is_selectable);
}

#[test]
fn shared_selectable_pipe_toggles_only_the_target_slot() {
    let mut s = SharedState::default();
    s.slot_added(shared_slot(42, BTreeMap::new()));
    s.slot_added(shared_slot(43, BTreeMap::new()));

    assert_eq!(
        s.pipe(
            pipe("toggle_selectable", None),
            shared_context(Some(43), Some(1))
        ),
        RenderResponse::Nothing
    );

    assert!(!s.slots.get(&42).expect("slot 42 missing").is_selectable);
    assert!(s.slots.get(&43).expect("slot 43 missing").is_selectable);
}

#[test]
fn shared_mouse_events_restore_row_targets_for_the_event_slot() {
    let mut s = SharedState::default();
    s.client_connected(1);
    s.update(
        Event::PermissionRequestResult(PermissionStatus::Granted),
        shared_context(None, None),
    );
    s.slot_added(shared_slot(42, BTreeMap::new()));
    s.slot_added(shared_slot(43, BTreeMap::new()));
    s.slot_frames.insert(
        (42, 1),
        SlotFrameState {
            row_targets: vec![Some(RowTarget::Tab(2))],
            last_rows: 20,
        },
    );
    s.slot_frames.insert(
        (43, 1),
        SlotFrameState {
            row_targets: vec![Some(RowTarget::Tab(3))],
            last_rows: 20,
        },
    );

    assert_eq!(
        s.update(
            Event::Mouse(Mouse::LeftClick(0, 0)),
            shared_context(Some(43), Some(1))
        ),
        RenderResponse::Nothing
    );

    let state = s.clients.get(&1).expect("client missing");
    assert_eq!(
        state.row_targets.first().copied().flatten(),
        Some(RowTarget::Tab(3))
    );
    assert_eq!(state.last_rows, 20);
}

#[test]
fn shared_activity_pipe_seeds_clients_connected_later() {
    let mut s = SharedState::default();
    let payload =
        r#"{"zsession":"sess","name":"job","pane_id":7,"todos":[{"status":"pending","text":"t"}]}"#;

    assert_eq!(
        s.pipe(
            pipe("activity", Some(payload.into())),
            shared_context(None, None)
        ),
        RenderResponse::All
    );
    s.client_connected(9);

    assert!(
        s.clients
            .get(&9)
            .expect("client missing")
            .activity
            .contains_key("sess\u{1}pid:7")
    );
}

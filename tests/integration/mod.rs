//! Integration tests: drive the plugin through its public `ZellijPlugin`
//! API (`load` -> `update` -> `pipe`) the way the zellij host would.
//! Host functions are no-op stubs on non-wasm targets (zellij >= 0.45.0),
//! so permission requests and tab switches are safely ignored here.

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

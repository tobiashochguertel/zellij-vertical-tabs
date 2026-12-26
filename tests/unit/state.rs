use super::*;

// ---------- pane helpers ----------

#[test]
fn focused_pane_title_skips_plugins_and_placeholders() {
    let mut s = granted_state();
    s.pane_manifest = manifest_with(
        0,
        vec![
            pane(1, "agent", true, true),    // plugin focused - skipped
            pane(2, "Pane #2", false, true), // placeholder title -> None
        ],
    );
    assert_eq!(s.get_focused_pane_title(0), None);
    assert_eq!(s.get_focused_pane_id(0), Some(2));

    s.pane_manifest = manifest_with(0, vec![pane(3, "vim main.rs", false, true)]);
    assert_eq!(s.get_focused_pane_title(0).as_deref(), Some("vim main.rs"));
}

#[test]
fn activity_keys_prefer_pane_title_else_tab_name() {
    let mut s = granted_state();
    s.own_session = "sess".into();
    s.pane_manifest = manifest_with(0, vec![pane(1, "build", false, true)]);
    let t = tab(0, "Tab #1", true);
    let (pid_key, name_key) = s.activity_keys_for_tab(&t);
    assert_eq!(pid_key.as_deref(), Some("sess\u{1}pid:1"));
    assert_eq!(name_key, "sess\u{1}build");

    // no panes -> falls back to tab name
    s.pane_manifest = PaneManifest::default();
    let t2 = tab(1, "work", false);
    let (pid_key2, name_key2) = s.activity_keys_for_tab(&t2);
    assert_eq!(pid_key2, None);
    assert_eq!(name_key2, "sess\u{1}work");
}

#[test]
fn active_tab_panes_filters_and_sorts() {
    let mut s = granted_state();
    s.tabs = vec![tab(0, "a", true)];
    s.active_tab_idx = 1;
    s.pane_manifest = manifest_with(
        0,
        vec![
            pane(2, "t2", false, false),
            pane(1, "plug", true, false),
            pane(0, "t1", false, true),
        ],
    );
    let ids: Vec<u32> = s.active_tab_panes().iter().map(|p| p.id).collect();
    assert_eq!(ids, vec![0, 2]); // plugin filtered, sorted by id

    s.style.show_plugin_panes = true;
    let ids: Vec<u32> = s.active_tab_panes().iter().map(|p| p.id).collect();
    assert_eq!(ids, vec![0, 2, 1]); // plugins last

    s.style.show_panes = false;
    assert!(s.active_tab_panes().is_empty());
}

#[test]
fn prune_stale_activity_drops_unmatched() {
    let mut s = granted_state();
    s.own_session = "sess".into();
    s.tabs = vec![tab(0, "work", true)];
    s.pane_manifest = manifest_with(0, vec![pane(1, "vim", false, true)]);
    s.activity.insert(
        activity_key_by_pane_id("sess", 1),
        activity::Activity::default(),
    );
    s.activity.insert(
        activity_key_by_name("sess", "gone"),
        activity::Activity::default(),
    );
    s.prune_stale_activity();
    assert_eq!(s.activity.len(), 1);
    assert!(s.activity.contains_key("sess\u{1}pid:1"));
}

// ---------- update() ----------

#[test]
fn update_queues_events_until_permissions_granted() {
    let mut s = State::default();
    let tabs = vec![tab(0, "a", true)];
    assert!(!s.update(Event::TabUpdate(tabs.clone())));
    assert_eq!(s.pending_events.len(), 1);

    let rendered = s.update(Event::PermissionRequestResult(PermissionStatus::Granted));
    assert!(rendered);
    assert!(s.permissions_granted);
    assert!(s.pending_events.is_empty());
    assert_eq!(s.tabs, tabs);
}

#[test]
fn update_tab_update_sets_active_and_dirty_flag() {
    let mut s = granted_state();
    let tabs = vec![tab(0, "a", false), tab(1, "b", true)];
    assert!(s.update(Event::TabUpdate(tabs.clone())));
    assert_eq!(s.active_tab_idx, 2);
    assert_eq!(s.tabs, tabs);
    // identical update -> nothing to re-render
    assert!(!s.update(Event::TabUpdate(tabs)));
}

#[test]
fn update_pane_update_always_renders() {
    let mut s = granted_state();
    assert!(s.update(Event::PaneUpdate(PaneManifest::default())));
}

#[test]
fn update_session_update_tracks_own_session() {
    let mut s = granted_state();
    let sessions = vec![
        SessionInfo {
            name: "other".into(),
            is_current_session: false,
            ..Default::default()
        },
        SessionInfo {
            name: "mine".into(),
            is_current_session: true,
            ..Default::default()
        },
    ];
    assert!(s.update(Event::SessionUpdate(sessions.clone(), vec![])));
    assert_eq!(s.own_session, "mine");
    assert!(!s.update(Event::SessionUpdate(sessions, vec![])));
}

#[test]
fn update_mouse_scroll_is_noop_host_call() {
    let mut s = granted_state();
    s.tabs = vec![tab(0, "a", true), tab(1, "b", false)];
    s.active_tab_idx = 1;
    // host fns are no-ops natively; must not panic
    assert!(!s.update(Event::Mouse(Mouse::ScrollDown(0))));
    assert!(!s.update(Event::Mouse(Mouse::ScrollUp(0))));
}

// ---------- pipe() ----------

#[test]
fn pipe_selectable_messages_toggle_flag() {
    let mut s = granted_state();
    assert!(!s.pipe(pipe("set_selectable", Some("true".into()))));
    assert!(s.is_selectable);
    assert!(!s.pipe(pipe("toggle_selectable", None)));
    assert!(!s.is_selectable);
    assert!(!s.pipe(pipe("set_selectable", Some("bogus".into()))));
    assert!(!s.is_selectable);
}

#[test]
fn pipe_activity_stores_by_pane_id_key() {
    let mut s = granted_state();
    let payload =
        r#"{"zsession":"sess","name":"job","pane_id":7,"todos":[{"status":"pending","text":"t"}]}"#;
    assert!(s.pipe(pipe("activity", Some(payload.into()))));
    assert!(s.activity.contains_key("sess\u{1}pid:7"));

    let by_name = r#"{"zsession":"sess","name":"job2","todos":[]}"#;
    assert!(s.pipe(pipe("activity", Some(by_name.into()))));
    assert!(s.activity.contains_key("sess\u{1}job2"));

    // malformed payload -> no render, nothing stored
    assert!(!s.pipe(pipe("activity", Some("not json".into()))));
    assert!(!s.pipe(pipe("unknown_pipe", None)));
}

// ---------- click routing ----------

#[test]
fn get_tab_at_row_direct_hit_and_overflow() {
    let mut s = granted_state();
    s.tabs = (0..3).map(|i| tab(i, &format!("t{}", i), i == 1)).collect();
    s.active_tab_idx = 2;
    s.last_rows = 10;
    assert_eq!(s.get_tab_at_row(0), Some(1));
    assert_eq!(s.get_tab_at_row(2), Some(3));

    // many tabs, small rows -> row 0 is the "above" indicator
    s.tabs = (0..10)
        .map(|i| tab(i, &format!("t{}", i), i == 5))
        .collect();
    s.active_tab_idx = 6;
    s.last_rows = 5;
    assert!(s.get_tab_at_row(0).is_some());
}

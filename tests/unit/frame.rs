use super::*;
use zellij_vertical_tabs_and_panes::*;

#[test]
fn frame_all_tabs_fit() {
    let mut s = granted_state();
    s.tabs = vec![tab(0, "t0", false), tab(1, "t1", true), tab(2, "t2", false)];
    s.active_tab_idx = 2;
    s.style.show_panes = false;

    let (lines, targets) = s.build_frame(10, 20);

    assert_eq!(lines.len(), 10);
    assert_eq!(targets.len(), 10);
    assert!(visible(&lines[0]).starts_with("1:t0"));
    assert!(visible(&lines[1]).starts_with("2:t1 *")); // active gets indicator
    assert!(visible(&lines[2]).starts_with("3:t2"));
    for i in 0..3 {
        assert!(matches!(targets[i], Some(RowTarget::Tab(n)) if n == i as u32 + 1));
    }
    for t in &targets[3..] {
        assert!(t.is_none());
    }
}

#[test]
fn frame_overflow_indicators_and_targets() {
    let mut s = granted_state();
    s.style.show_panes = false;
    s.tabs = (0..10)
        .map(|i| tab(i, &format!("t{}", i), i == 5))
        .collect();
    s.active_tab_idx = 6;

    let (lines, targets) = s.build_frame(5, 20);

    assert_eq!(lines.len(), 5);
    assert!(visible(&lines[0]).starts_with("  ^ +4")); // 4 tabs above
    assert!(visible(&lines[4]).starts_with("  v +3")); // 3 tabs below
    assert!(visible(&lines[1]).starts_with("5:t4"));
    assert!(visible(&lines[2]).starts_with("6:t5 *")); // active tab keeps its mark
    assert!(visible(&lines[3]).starts_with("7:t6"));
    assert!(targets[0].is_none() && targets[4].is_none());
    assert!(matches!(targets[1], Some(RowTarget::Tab(5))));
    assert!(matches!(targets[2], Some(RowTarget::Tab(6))));
    assert!(matches!(targets[3], Some(RowTarget::Tab(7))));
}

#[test]
fn frame_pane_rows_under_active_tab() {
    let mut s = granted_state();
    s.tabs = vec![tab(0, "a", true), tab(1, "b", false)];
    s.active_tab_idx = 1;
    s.pane_manifest = manifest_with(
        0,
        vec![pane(5, "bash", false, true), pane(6, "htop", false, false)],
    );

    let (lines, targets) = s.build_frame(6, 20);

    assert!(visible(&lines[0]).starts_with("1:a *"));
    assert!(visible(&lines[1]).starts_with("  └ bash *")); // focused pane
    assert!(visible(&lines[2]).starts_with("  └ htop"));
    assert!(visible(&lines[3]).starts_with("2:b"));
    assert!(matches!(
        targets[1],
        Some(RowTarget::Pane(PaneId::Terminal(5), 1))
    ));
    assert!(matches!(
        targets[2],
        Some(RowTarget::Pane(PaneId::Terminal(6), 1))
    ));
    assert!(matches!(targets[3], Some(RowTarget::Tab(2))));
}

#[test]
fn frame_activity_rows_have_no_target() {
    let mut s = granted_state();
    s.own_session = "sess".into();
    s.style.show_panes = false;
    s.tabs = vec![tab(0, "work", true)];
    s.active_tab_idx = 1;
    s.activity.insert(
        activity_key_by_name("sess", "work"),
        activity::Activity {
            todos: vec![activity::Todo {
                status: activity::TodoStatus::Pending,
                text: "ship it".into(),
            }],
            ..Default::default()
        },
    );

    let (lines, targets) = s.build_frame(5, 20);

    assert!(visible(&lines[0]).starts_with("1:work *"));
    assert!(visible(&lines[1]).starts_with("  ☐ ship it"));
    assert!(matches!(targets[0], Some(RowTarget::Tab(1))));
    assert!(targets[1].is_none()); // activity rows are not clickable targets
}

#[test]
fn frame_padding_top_reserves_rows() {
    let mut s = granted_state();
    s.style.show_panes = false;
    s.style.padding_top = 2;
    s.tabs = vec![tab(0, "a", true)];
    s.active_tab_idx = 1;

    let (lines, targets) = s.build_frame(5, 20);

    assert_eq!(lines.len(), 5);
    assert_eq!(visible(&lines[0]), " ".repeat(20));
    assert_eq!(visible(&lines[1]), " ".repeat(20));
    assert!(visible(&lines[2]).starts_with("1:a *"));
    assert!(targets[0].is_none() && targets[1].is_none());
}

#[test]
fn frame_pane_rows_shrink_visible_tab_window() {
    let mut s = granted_state();
    // 6 tabs, 5 rows: without panes, 3 tabs + 2 indicators fit.
    // Two panes under the active tab leave only 3 rows -> 1 tab + 2 indicators.
    s.tabs = (0..6).map(|i| tab(i, &format!("t{}", i), i == 2)).collect();
    s.active_tab_idx = 3;
    s.pane_manifest = manifest_with(
        2,
        vec![pane(1, "p1", false, true), pane(2, "p2", false, false)],
    );

    let (lines, targets) = s.build_frame(5, 20);

    let tab_rows = targets
        .iter()
        .filter(|t| matches!(t, Some(RowTarget::Tab(_))))
        .count();
    let pane_rows = targets
        .iter()
        .filter(|t| matches!(t, Some(RowTarget::Pane(..))))
        .count();
    assert_eq!(lines.len(), 5);
    assert_eq!(tab_rows, 1);
    assert_eq!(pane_rows, 2);
}

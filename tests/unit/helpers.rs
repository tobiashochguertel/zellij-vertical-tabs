use super::*;

#[test]
fn norm_session_name_strips_leading_symbol() {
    assert_eq!(norm_session_name("dev"), "dev");
    assert_eq!(norm_session_name("⚙ agent"), "agent");
    assert_eq!(norm_session_name("  spaced"), "spaced");
}

#[test]
fn activity_keys_format() {
    assert_eq!(activity_key_by_pane_id("sess", 7), "sess\u{1}pid:7");
    assert_eq!(activity_key_by_name("sess", "⚙ fix"), "sess\u{1}fix");
}

#[test]
fn expand_overflow_format_replaces_count() {
    let mut s = granted_state();
    s.style.overflow_above = "  ^ +{count} more".to_string();
    assert_eq!(
        s.expand_overflow_format(&s.style.overflow_above, 3),
        "  ^ +3 more"
    );
}

// ---------- calculate_visible_range ----------

#[test]
fn visible_range_all_fit() {
    assert_eq!(calculate_visible_range(5, 10, 2), (0, 5, 0, 0));
    assert_eq!(calculate_visible_range(0, 10, 0), (0, 0, 0, 0));
}

#[test]
fn visible_range_overflow_keeps_active() {
    // 10 tabs, 5 rows -> 3 visible + 2 indicators
    let (start, end, above, below) = calculate_visible_range(10, 5, 4);
    assert_eq!(end - start, 3);
    assert!(start <= 4 && 4 < end);
    assert_eq!(above, start);
    assert_eq!(below, 10 - end);
}

#[test]
fn visible_range_tiny_space() {
    let (start, end, above, below) = calculate_visible_range(10, 2, 4);
    assert_eq!((start, end, above, below), (0, 0, 10, 0));
}

// ---------- line building ----------

#[test]
fn build_line_pads_to_cols_and_appends_border() {
    let mut s = granted_state();
    s.style.border = "#[fg=240]│".into();
    let st = parse_styled_string("hi");
    let line = s.build_line(&st, 10, false);
    assert!(line.starts_with("hi"));
    assert!(line.contains("\x1b[38;5;240m│"));
    // content padded to cols - border(1) = 9 visible columns
    assert_eq!(visible(&line), "hi       │");
}

#[test]
fn build_line_truncates_overflow() {
    let s = granted_state();
    let mut st = StyledText::new();
    st.push("x".repeat(20), InlineStyle::default());
    let line = s.build_line(&st, 5, false);
    assert_eq!(line, "xxxxx");
}

#[test]
fn build_empty_line_respects_border() {
    let mut s = granted_state();
    assert_eq!(s.build_empty_line(4), "    ");
    s.style.border = "│".into();
    assert!(s.build_empty_line(4).ends_with('│'));
}

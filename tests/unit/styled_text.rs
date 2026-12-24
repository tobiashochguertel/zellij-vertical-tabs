use super::*;

#[test]
fn styled_text_skips_empty_and_measures_width() {
    let mut st = StyledText::new();
    st.push("".into(), InlineStyle::default());
    st.push("ab".into(), InlineStyle::default());
    st.push("cd".into(), InlineStyle::default());
    assert_eq!(st.segments.len(), 2);
    assert_eq!(st.display_width(), 4);
}

#[test]
fn styled_text_ansi_wraps_styled_segments() {
    let mut st = StyledText::new();
    st.push("plain".into(), InlineStyle::default());
    st.push("hot".into(), parse_style_directive("bold"));
    let ansi = st.to_ansi();
    assert!(ansi.starts_with("plain"));
    assert!(ansi.contains("\x1b[0m\x1b[1mhot"));
    assert!(ansi.ends_with("\x1b[0m"));
}

#[test]
fn styled_text_truncate_respects_display_width() {
    let mut st = StyledText::new();
    st.push("hello".into(), InlineStyle::default());
    st.push("abcdef".into(), InlineStyle::default());
    let t = st.truncate(7);
    assert_eq!(t.display_width(), 7);
    assert_eq!(t.segments[0].text, "hello");
    assert_eq!(t.segments[1].text, "ab");
}

#[test]
fn truncate_string_behaviour() {
    assert_eq!(truncate_string("short", 10), "short");
    assert_eq!(truncate_string("a-long-name", 6), "a-l...");
    assert_eq!(truncate_string("abc", 2), "..");
    assert_eq!(truncate_string("ab", 3), "ab");
}

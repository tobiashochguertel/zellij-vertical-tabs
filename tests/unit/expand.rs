use super::*;

#[test]
fn expand_format_renders_index_name_and_indicators() {
    let mut s = granted_state();
    s.tabs = vec![tab(0, "work", true)];
    let mut t = s.tabs[0].clone();
    t.is_fullscreen_active = true;
    t.is_sync_panes_active = true;
    let st = s.expand_tmux_format("#[bold]{index}:{name} {indicators}", &t, 1);
    assert_eq!(plain(&st), "1:work ZS*"); // fullscreen + sync + active
    assert!(st.to_ansi().contains("\x1b[1m"));
}

#[test]
fn expand_format_rename_tab_placeholder() {
    let mut s = granted_state();
    s.mode_info.mode = InputMode::RenameTab;
    let t = tab(0, "", true);
    let st = s.expand_tmux_format("{name}", &t, 1);
    assert_eq!(st.to_ansi(), "Enter name...");
}

#[test]
fn expand_format_name_falls_back_to_pane_title() {
    let mut s = granted_state();
    s.pane_manifest = manifest_with(0, vec![pane(1, "cargo build", false, true)]);
    let t = tab(0, "Tab #1", true);
    let st = s.expand_tmux_format("{name}", &t, 1);
    assert_eq!(st.to_ansi(), "cargo build");
}

#[test]
fn expand_format_explicit_width_and_max_name_length() {
    let mut s = granted_state();
    s.style.max_name_length = 5;
    let t = tab(0, "verylongname", true);
    assert_eq!(s.expand_tmux_format("{name}", &t, 1).to_ansi(), "ve...");
    assert_eq!(
        s.expand_tmux_format("{=8:name}", &t, 1).to_ansi(),
        "veryl..."
    );
}

#[test]
fn expand_pane_format_renders_title_and_id() {
    let s = granted_state();
    let p = pane(7, "editor", false, true);
    let st = s.expand_pane_format("  └ {title} ({id})", &p, 1);
    assert_eq!(st.to_ansi(), "  └ editor (7)");

    let unnamed = pane(9, "", false, false);
    let st = s.expand_pane_format("{title}", &unnamed, 1);
    assert_eq!(st.to_ansi(), "Pane #9");
}

mod expand;
mod frame;
mod helpers;
mod parsing;
mod state;
mod styled_text;

use zellij_tile::prelude::*;
use zellij_vertical_tabs_and_panes::*;
// The prelude exports its own StyledText; prefer the plugin's.
use zellij_vertical_tabs_and_panes::StyledText;

// ---------- shared fixtures ----------

fn tab(position: usize, name: &str, active: bool) -> TabInfo {
    TabInfo {
        position,
        name: name.to_string(),
        active,
        ..Default::default()
    }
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
    let mut m = PaneManifest::default();
    m.panes.insert(position, panes);
    m
}

fn pipe(name: &str, payload: Option<String>) -> PipeMessage {
    PipeMessage::new(PipeSource::Keybind, name, &payload, &None, false)
}

fn granted_state() -> State {
    State {
        permissions_granted: true,
        ..Default::default()
    }
}

/// Concatenated segment text, ignoring styles.
fn plain(st: &StyledText) -> String {
    st.segments.iter().map(|s| s.text.as_str()).collect()
}

/// Strip ANSI escape sequences from a rendered line.
fn visible(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for c2 in chars.by_ref() {
                if c2 == 'm' {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

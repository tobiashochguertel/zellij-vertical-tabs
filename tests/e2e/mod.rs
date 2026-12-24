//! End-to-end tests: build the wasm plugin and drive it inside a real
//! zellij session (sandboxed config dir, like `mise run try` does).
//!
//! These are placeholders until the e2e harness exists — the harness
//! needs a way to script a headless zellij session (e.g. spawning
//! `zellij --config-dir` in a PTY, granting plugin permissions, sending
//! input and asserting on the rendered sidebar output). The official
//! rust-plugin-example dev-workspace layout is the reference approach.
//! See https://github.com/tobiashochguertel/zellij-vertical-tabs/issues/1

#[test]
#[ignore = "e2e harness not implemented yet"]
fn wasm_plugin_renders_sidebar_in_real_session() {}

#[test]
#[ignore = "e2e harness not implemented yet"]
fn wasm_plugin_click_switches_tab_in_real_session() {}

//! End-to-end tests: build the wasm plugin and drive it inside a real
//! zellij session running in a detached tmux session (sandboxed config
//! dir, like `mise run try` does).
//!
//! Harness: `tmux new-session -d` spawns zellij on a dedicated tmux
//! socket; `send-keys` feeds input and `capture-pane -p` reads the
//! rendered screen for assertions. Run via `mise run e2e` (builds the
//! wasm first). Each test self-skips when tmux/zellij/wasm are missing.
//! See https://github.com/tobiashochguertel/zellij-vertical-tabs/issues/1

use std::path::PathBuf;
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

const WASM: &str = "target/wasm32-wasip1/release/zellij-vertical-tabs-and-panes.wasm";
const SANDBOX: &str = "target/e2e/zellij";
const TMUX_CONF: &str = "tests/fixtures/tmux.conf";
const ZELLIJ_CONF: &str = "tests/fixtures/zellij/config.kdl";

struct ZellijSession {
    socket: String,
    session: String,
}

impl ZellijSession {
    /// Spawn zellij inside a detached tmux session on a private socket.
    /// Returns `None` (test skips) if prerequisites are missing.
    fn spawn() -> Option<Self> {
        for (probe, what) in [
            (WASM, "plugin wasm — run `mise run e2e` or `mise run build` first"),
            ("examples/vertical-tabs-left.kdl", "example layout"),
        ] {
            if !PathBuf::from(probe).exists() {
                eprintln!("e2e skipped: {what} missing ({probe})");
                return None;
            }
        }
        for bin in ["tmux", "zellij"] {
            if Command::new(bin).arg("--version").output().is_err() {
                eprintln!("e2e skipped: {bin} not on PATH");
                return None;
            }
        }

        let socket = format!("zvt-e2e-{}", std::process::id());
        let session = "zvt-e2e".to_string();

        // Sandbox config dir: plugin wasm + rewritten layout.
        // A config.kdl marks zellij as "not first run", suppressing the
        // welcome/setup wizard that would swallow our keystrokes.
        Command::new("mkdir")
            .args(["-p", &format!("{SANDBOX}/plugins"), &format!("{SANDBOX}/layouts")])
            .status()
            .ok()?;
        // Dedicated configs (checked-in fixtures): deterministic zellij
        // config + tmux config, independent of the user's ~/.config/zellij
        // and ~/.tmux.conf.
        for src in [ZELLIJ_CONF, TMUX_CONF] {
            if !PathBuf::from(src).exists() {
                eprintln!("e2e skipped: {src} missing");
                return None;
            }
        }
        Command::new("cp")
            .args([ZELLIJ_CONF, &format!("{SANDBOX}/config.kdl")])
            .status()
            .ok()?;
        let wasm_dst = format!("{SANDBOX}/plugins/zellij-vertical-tabs-and-panes.wasm");
        Command::new("cp").args([WASM, &wasm_dst]).status().ok()?;
        let layout = std::fs::read_to_string("examples/vertical-tabs-left.kdl")
            .ok()?
            .replace(
                "file:~/.config/zellij/plugins/zellij-vertical-tabs-and-panes.wasm",
                &format!("file:{wasm_dst}"),
            );
        let layout_dst = format!("{SANDBOX}/layouts/vertical-tabs-left.kdl");
        std::fs::write(&layout_dst, layout).ok()?;

        let cwd = std::env::current_dir().unwrap().display().to_string();
        let zellij = format!(
            "env -u ZELLIJ zellij --config-dir '{cwd}/{SANDBOX}' --layout vertical-tabs-left"
        );
        let s = Self { socket, session };
        let ok = s
            .tmux(&[
                "new-session", "-d", "-x", "200", "-y", "50", "-s", &s.session, &zellij,
            ])
            .map(|o| o.status.success())
            .unwrap_or(false);
        if !ok {
            eprintln!("e2e skipped: tmux new-session failed");
            return None;
        }
        Some(s)
    }

    fn tmux(&self, args: &[&str]) -> std::io::Result<std::process::Output> {
        let mut cmd = Command::new("tmux");
        cmd.args(["-L", &self.socket, "-f", TMUX_CONF]);
        cmd.args(args);
        cmd.output()
    }

    fn capture(&self) -> String {
        self.tmux(&["capture-pane", "-p", "-t", &self.session])
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    }

    fn send(&self, keys: &[&str]) {
        let mut args = vec!["send-keys", "-t", &self.session];
        args.extend_from_slice(keys);
        let _ = self.tmux(&args);
    }

    fn send_str(&self, s: &str) {
        self.send(&["-l", s]);
    }

    /// Poll the screen until `needle` appears or `timeout` elapses.
    /// Drives past zellij's first-run welcome wizard (Enter = approve)
    /// and grants plugin permission prompts ("y") automatically.
    fn wait_for(&self, needle: &str, timeout: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            let screen = self.capture();
            if screen.contains(needle) {
                return true;
            }
            if screen.contains("Welcome to Zellij") {
                self.send(&["Enter"]);
            } else if screen.to_lowercase().contains("permission") {
                // The permission prompt renders inside the plugin pane, but
                // keystrokes go to the *focused* pane — focus it first.
                self.send(&["M-Left"]);
                sleep(Duration::from_millis(300));
                self.send_str("y");
            }
            sleep(Duration::from_millis(400));
        }
        false
    }

    fn alive(&self) -> bool {
        self.tmux(&["has-session", "-t", &self.session])
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
}

impl Drop for ZellijSession {
    fn drop(&mut self) {
        let _ = self.tmux(&["kill-session", "-t", &self.session]);
        let _ = self.tmux(&["kill-server"]);
    }
}

const LOAD_TIMEOUT: Duration = Duration::from_secs(60);

#[test]
#[ignore = "spawns a real zellij session — run via `mise run e2e`"]
fn wasm_plugin_renders_sidebar_and_tracks_tabs() {
    let Some(z) = ZellijSession::spawn() else { return };

    // 1. Sidebar renders: active tab marker + pane listing (show_panes "└").
    assert!(
        z.wait_for("└", LOAD_TIMEOUT),
        "pane listing marker '└' never appeared. Screen:\n{}",
        z.capture()
    );

    // 2. Renaming the tab updates the sidebar (Ctrl+t → tab mode, r → rename).
    z.send(&["C-t"]);
    sleep(Duration::from_millis(300));
    z.send_str("r");
    sleep(Duration::from_millis(300));
    z.send_str("e2e-tab");
    z.send(&["Enter"]);
    assert!(
        z.wait_for("e2e-tab", Duration::from_secs(15)),
        "sidebar never rendered 'e2e-tab'. Screen:\n{}",
        z.capture()
    );

    // 3. New tab shows up in the sidebar (active row becomes "▶ 2").
    z.send(&["C-t"]);
    sleep(Duration::from_millis(300));
    z.send_str("n");
    assert!(
        z.wait_for("▶ 2", Duration::from_secs(15)),
        "sidebar never rendered a second tab row. Screen:\n{}",
        z.capture()
    );
    assert!(z.alive(), "zellij session died during the test");
}

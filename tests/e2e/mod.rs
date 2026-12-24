//! End-to-end tests: build the wasm plugin and drive it inside a real
//! zellij session running in a detached tmux session (sandboxed config
//! dir, like `mise run try` does).
//!
//! Harness: `tmux new-session -d` spawns zellij on a private tmux socket
//! (`-L`) with a dedicated config (`-f tests/fixtures/tmux.conf`), and
//! zellij itself runs with a sandbox `--config-dir` seeded from
//! `tests/fixtures/zellij/` — neither the user's `~/.tmux.conf` nor
//! `~/.config/zellij` is read or written.
//!
//! Input goes through `tmux send-keys`; screen assertions read
//! `tmux capture-pane -p`. Zellij itself is driven with `zellij action`
//! commands typed into the session's shell pane (deterministic — no
//! keybind guessing). The plugin permission prompt is auto-granted by
//! focusing the plugin pane (`Alt+Left`) and sending `y`.
//!
//! Run via `mise run e2e` (builds the wasm first, runs serially). Each
//! test self-skips when tmux/zellij/wasm are missing.
//!
//! NOT covered: mouse click-to-switch (`switch_tab_to` via MouseInput) —
//! tmux `send-keys` cannot inject mouse coordinates headless, and the
//! plugin's pipe handler exposes no switch message. Manual verification
//! only. The equivalent state transition is covered via `go-to-tab`.
//! See https://github.com/tobiashochguertel/zellij-vertical-tabs/issues/10

use std::cell::Cell;
use std::path::PathBuf;
use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

const WASM: &str = "target/wasm32-wasip1/release/zellij-vertical-tabs-and-panes.wasm";
const SANDBOX: &str = "target/e2e/zellij";
const TMUX_CONF: &str = "tests/fixtures/tmux.conf";
const ZELLIJ_CONF: &str = "tests/fixtures/zellij/config.kdl";
const LOAD_TIMEOUT: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(400);

struct ZellijSession {
    socket: String,
    session: String,
    /// True while the plugin pane (left sidebar) has focus.
    plugin_focused: Cell<bool>,
}

impl ZellijSession {
    /// Spawn zellij inside a detached tmux session on a private socket.
    /// Returns `None` (test skips) if prerequisites are missing.
    fn spawn(height: u16) -> Option<Self> {
        for (probe, what) in [
            (
                WASM,
                "plugin wasm — run `mise run e2e` or `mise run build` first",
            ),
            ("examples/vertical-tabs-left.kdl", "example layout"),
            (TMUX_CONF, "tmux config fixture"),
            (ZELLIJ_CONF, "zellij config fixture"),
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

        // Unique per test within one cargo run — if a crashed test leaves a
        // zombie zellij session, the next `attach -c` must create its own
        // rather than attach to the stale one.
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let socket = format!("zvt-e2e-{}-{n}", std::process::id());
        let session = format!("zvte2e-{}-{n}", std::process::id());

        // Sandbox config dir: plugin wasm, rewritten layout, fixture config.
        for dir in ["plugins", "layouts"] {
            Command::new("mkdir")
                .args(["-p", &format!("{SANDBOX}/{dir}")])
                .status()
                .ok()?;
        }
        Command::new("cp")
            .args([ZELLIJ_CONF, &format!("{SANDBOX}/config.kdl")])
            .status()
            .ok()?;
        let wasm_dst = format!("{SANDBOX}/plugins/zellij-vertical-tabs-and-panes.wasm");
        Command::new("cp").args([WASM, &wasm_dst]).status().ok()?;
        let plugin_url = format!("file:{wasm_dst}");
        let layout = std::fs::read_to_string("examples/vertical-tabs-left.kdl")
            .ok()?
            .replace(
                "file:~/.config/zellij/plugins/zellij-vertical-tabs-and-panes.wasm",
                &plugin_url,
            );
        std::fs::write(format!("{SANDBOX}/layouts/vertical-tabs-left.kdl"), layout).ok()?;

        let cwd = std::env::current_dir().unwrap().display().to_string();
        // `attach -c` creates a session with a deterministic name (plain
        // `--session` only attaches to existing ones) so pipe payloads can
        // carry a matching `zsession` for activity-key matching.
        let zellij = format!(
            "env -u ZELLIJ zellij --config-dir '{cwd}/{SANDBOX}' attach -c '{session}' options --default-layout vertical-tabs-left"
        );
        let s = Self {
            socket,
            session,
            plugin_focused: Cell::new(false),
        };
        let ok = s
            .tmux(&[
                "new-session",
                "-d",
                "-x",
                "200",
                "-y",
                &height.to_string(),
                "-s",
                &s.session,
                &zellij,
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

    /// Capture with ANSI escape sequences kept (for color assertions).
    fn capture_styled(&self) -> String {
        self.tmux(&["capture-pane", "-p", "-e", "-t", &self.session])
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

    /// Type a command into the session's shell pane and press Enter.
    /// Refocuses the terminal pane first if the plugin pane was focused
    /// (e.g. to grant the permission prompt).
    fn run_cmd(&self, cmd: &str) {
        if self.plugin_focused.replace(false) {
            self.send(&["M-Right"]);
            sleep(POLL);
        }
        self.send_str(cmd);
        self.send(&["Enter"]);
        sleep(Duration::from_millis(300));
    }

    /// Poll the screen until `needle` appears or `timeout` elapses.
    /// Drives past zellij's first-run welcome wizard (Enter = approve),
    /// grants plugin permission prompts (focus plugin pane → "y"), and
    /// accepts other y/n confirmations.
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
                self.plugin_focused.set(true);
                sleep(Duration::from_millis(300));
                self.send_str("y");
            } else if screen.contains("(y/n)") {
                self.send_str("y");
            }
            sleep(POLL);
        }
        false
    }

    /// Poll the screen until `needle` is GONE or `timeout` elapses.
    fn wait_gone(&self, needle: &str, timeout: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            let screen = self.capture();
            if !screen.contains(needle) {
                return true;
            }
            if screen.contains("Welcome to Zellij") {
                self.send(&["Enter"]);
            } else if screen.to_lowercase().contains("permission") {
                self.send(&["M-Left"]);
                self.plugin_focused.set(true);
                sleep(Duration::from_millis(300));
                self.send_str("y");
            } else if screen.contains("(y/n)") {
                self.send_str("y");
            }
            sleep(POLL);
        }
        false
    }

    /// Poll until `needle` occurs exactly `n` times on screen.
    fn wait_count(&self, needle: &str, n: usize, timeout: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if self.capture().matches(needle).count() == n {
                return true;
            }
            sleep(POLL);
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
        // Killing the tmux session only *detaches* the zellij session — it
        // lingers on the shared zellij server. Delete it by its known name.
        let _ = Command::new("zellij")
            .args(["delete-session", &self.session, "-f"])
            .status();
    }
}

/// The sidebar rendered with an active tab and its `show_panes` row.
fn sidebar_up(z: &ZellijSession) -> bool {
    z.wait_for("└", LOAD_TIMEOUT)
}

// --- scenarios (issue #10) -------------------------------------------------

#[test]
#[ignore = "spawns a real zellij session — run via `mise run e2e`"]
fn wasm_plugin_renders_sidebar_and_tracks_tabs() {
    let Some(z) = ZellijSession::spawn(50) else {
        return;
    };

    // 1. Sidebar renders: active tab marker + pane listing (show_panes "└").
    assert!(
        sidebar_up(&z),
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

#[test]
#[ignore = "spawns a real zellij session — run via `mise run e2e`"]
fn switching_tabs_moves_active_marker() {
    let Some(z) = ZellijSession::spawn(50) else {
        return;
    };
    assert!(sidebar_up(&z), "sidebar never rendered:\n{}", z.capture());

    z.run_cmd("zellij action rename-tab first");
    assert!(z.wait_for("first", Duration::from_secs(10)));

    z.run_cmd("zellij action new-tab");
    assert!(
        z.wait_for("▶ 2", Duration::from_secs(15)),
        "second tab row missing:\n{}",
        z.capture()
    );

    // Switch back to tab 1: the active marker must move to its row.
    z.run_cmd("zellij action go-to-tab 1");
    assert!(
        z.wait_for("▶ 1 first", Duration::from_secs(15)),
        "active marker did not move to tab 1:\n{}",
        z.capture()
    );
}

#[test]
#[ignore = "spawns a real zellij session — run via `mise run e2e`"]
fn closing_tab_removes_its_row() {
    let Some(z) = ZellijSession::spawn(50) else {
        return;
    };
    assert!(sidebar_up(&z), "sidebar never rendered:\n{}", z.capture());

    z.run_cmd("zellij action new-tab");
    assert!(
        z.wait_for("▶ 2", Duration::from_secs(15)),
        "second tab row missing:\n{}",
        z.capture()
    );

    z.run_cmd("zellij action close-tab");
    assert!(
        z.wait_gone("▶ 2", Duration::from_secs(15)),
        "second tab row still rendered after close-tab:\n{}",
        z.capture()
    );
    assert!(
        z.wait_for("▶ 1", Duration::from_secs(10)),
        "active marker did not return to tab 1:\n{}",
        z.capture()
    );
}

#[test]
#[ignore = "spawns a real zellij session — run via `mise run e2e`"]
fn pane_open_and_close_updates_pane_rows() {
    let Some(z) = ZellijSession::spawn(50) else {
        return;
    };
    assert!(sidebar_up(&z), "sidebar never rendered:\n{}", z.capture());

    // One pane row under the active tab initially.
    assert!(
        z.wait_count("└", 1, Duration::from_secs(10)),
        "expected exactly one pane row:\n{}",
        z.capture()
    );

    // Open a second pane → a second `└` row appears under the active tab.
    z.run_cmd("zellij action new-pane");
    assert!(
        z.wait_count("└", 2, Duration::from_secs(15)),
        "second pane row never appeared:\n{}",
        z.capture()
    );

    // Pane titles feed pane_format — renaming the focused pane updates its row.
    z.run_cmd("zellij action rename-pane e2epane");
    assert!(
        z.wait_for("e2epane", Duration::from_secs(10)),
        "renamed pane title missing from sidebar:\n{}",
        z.capture()
    );

    // The focused pane row uses pane_format_active (accent) vs pane_format
    // (muted). `capture-pane -e` returns whole screen lines whose right side
    // is shell output, so crop to the sidebar's first 18 visible columns
    // (pane size=18 in the layout) and reduce to the escape signature —
    // text and padding stripped, so the same title echo elsewhere can't
    // match and styling is all that's compared.
    let sidebar_cell = |line: &str| -> String {
        let mut out = String::new();
        let mut visible = 0;
        let mut chars = line.chars();
        while let Some(c) = chars.next() {
            if c == '\u{1b}' {
                // Copy the escape verbatim: CSI is ESC '[' params final-byte.
                out.push(c);
                match chars.next() {
                    Some('[') => {
                        out.push('[');
                        for c in chars.by_ref() {
                            out.push(c);
                            if ('@'..='~').contains(&c) {
                                break;
                            }
                        }
                    }
                    Some(other) => out.push(other),
                    None => break,
                }
                continue;
            }
            if visible >= 18 {
                break;
            }
            out.push(c);
            visible += 1;
        }
        out
    };
    let sig_for = |s: &str, title: &str| -> Option<String> {
        s.lines()
            .find(|l| l.contains(&format!("└ {title}")))
            .map(|l| {
                sidebar_cell(l)
                    .replace(&format!("└ {title}"), "")
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect()
            })
    };
    let styled = z.capture_styled();
    let focused_sig = sig_for(&styled, "e2epane").expect("focused pane row missing");
    let unfocused_sig = sig_for(&styled, "Pane #1").expect("unfocused pane row missing");
    assert_ne!(
        focused_sig, unfocused_sig,
        "focused and unfocused pane rows rendered with identical styling:\n{styled}"
    );

    // Move focus to pane #1 → styling swaps: each row keeps its title but
    // now carries the other row's escape signature.
    z.run_cmd("zellij action focus-previous-pane");
    let mut swapped = false;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) && !swapped {
        let s = z.capture_styled();
        if let (Some(e), Some(p)) = (sig_for(&s, "e2epane"), sig_for(&s, "Pane #1")) {
            swapped = e == unfocused_sig && p == focused_sig;
        }
        sleep(POLL);
    }
    assert!(
        swapped,
        "active pane styling did not follow focus:\n{}",
        z.capture_styled()
    );

    // Close the focused pane → back to one pane row.
    z.run_cmd("zellij action close-pane");
    assert!(
        z.wait_count("└", 1, Duration::from_secs(15)),
        "pane row still rendered after close-pane:\n{}",
        z.capture()
    );
}

#[test]
#[ignore = "spawns a real zellij session — run via `mise run e2e`"]
fn overflow_indicators_appear_when_tabs_exceed_viewport() {
    // Short viewport (14 rows) so a handful of tabs overflows the sidebar.
    let Some(z) = ZellijSession::spawn(14) else {
        return;
    };
    assert!(
        z.wait_for("▶", LOAD_TIMEOUT),
        "sidebar never rendered:\n{}",
        z.capture()
    );

    // Fourteen tabs cannot fit in ~11 usable sidebar rows. The new tabs
    // land focused at the end, so the hidden rows are *above* the viewport:
    // overflow_above renders as "  ^ +<count>".
    z.run_cmd("for i in 1 2 3 4 5 6 7 8 9 10 11 12 13; do zellij action new-tab; sleep 0.3; done");
    assert!(
        z.wait_for("^ +", Duration::from_secs(60)),
        "overflow_above indicator '^ +' never rendered:\n{}",
        z.capture()
    );

    // Jump back to tab 1: the list scrolls so the active row stays visible
    // and the hidden rows are now below → overflow_below "  v +<count>".
    z.run_cmd("zellij action go-to-tab 1");
    assert!(
        z.wait_for("v +", Duration::from_secs(15)),
        "overflow_below indicator 'v +' never rendered:\n{}",
        z.capture()
    );
    assert!(
        z.capture().contains('▶'),
        "active marker not visible after scrolling:\n{}",
        z.capture()
    );
}

#[test]
#[ignore = "spawns a real zellij session — run via `mise run e2e`"]
fn activity_pipe_renders_rows_and_prunes() {
    let Some(z) = ZellijSession::spawn(50) else {
        return;
    };
    assert!(sidebar_up(&z), "sidebar never rendered:\n{}", z.capture());

    // Rename the tab so the activity payload matches its name key.
    z.run_cmd("zellij action rename-tab e2e-act");
    assert!(z.wait_for("e2e-act", Duration::from_secs(10)));

    // Pipe an activity payload broadcast to all listening plugins (ours is
    // the only one); the todo must render as "  ☐ <text>" under the matching
    // tab. `zellij action pipe` stays open to stream plugin output back, so
    // it runs backgrounded (`&`) or the shell would block and swallow all
    // following commands. The "☐" marker never appears in the typed command
    // echo, which is why it — not the raw todo text — is asserted.
    let payload = format!(
        "{{\"zsession\":\"{}\",\"name\":\"e2e-act\",\"todos\":[{{\"status\":\"pending\",\"text\":\"e2e-todo-x\"}}]}}",
        z.session
    );
    z.run_cmd(&format!(
        "zellij action pipe --name activity -- '{payload}' &"
    ));
    assert!(
        z.wait_for("☐ e2e-todo-x", Duration::from_secs(20)),
        "activity row never rendered:\n{}",
        z.capture()
    );

    // Renaming the tab breaks the activity key match → row is pruned.
    z.run_cmd("zellij action rename-tab renamed-away");
    assert!(
        z.wait_gone("☐ e2e-todo-x", Duration::from_secs(15)),
        "activity row not pruned after its key stopped matching:\n{}",
        z.capture()
    );
}

#[test]
#[ignore = "spawns a real zellij session — run via `mise run e2e`"]
fn custom_format_applies_accent_color_to_active_row() {
    let Some(z) = ZellijSession::spawn(50) else {
        return;
    };
    assert!(sidebar_up(&z), "sidebar never rendered:\n{}", z.capture());

    // The fixture layout configures format_active ("▶ {index} {name}
    // {indicators}") with fg=accent — capture with -e keeps the ANSI escapes
    // so we can assert the configured styling applied.
    let styled = z.capture_styled();
    let active_line = styled.lines().find(|l| l.contains('▶')).unwrap_or_default();
    assert!(
        active_line.contains('▶') && active_line.contains('\u{1b}'),
        "active row missing ANSI styling:\n{styled}"
    );

    // Toggling sync mode must surface the configured indicator_sync "⇄"
    // token on the active row — proves the indicators config path renders.
    z.run_cmd("zellij action toggle-active-sync-tab");
    assert!(
        z.wait_for("⇄", Duration::from_secs(10)),
        "configured indicator_sync '⇄' never rendered:\n{}",
        z.capture()
    );
}

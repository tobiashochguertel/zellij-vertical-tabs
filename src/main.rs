use std::cmp::{max, min};
use std::collections::BTreeMap;
use unicode_width::UnicodeWidthStr;
use zellij_tile::prelude::*;

// ========== COLOR SYSTEM ==========

/// Color specification supporting default, 256-color, and RGB
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum ColorSpec {
    /// Use terminal default color
    #[default]
    Default,
    /// 256-color palette index (0-255)
    EightBit(u8),
    /// True color RGB
    Rgb(u8, u8, u8),
}

impl ColorSpec {
    /// Generate ANSI escape code for foreground color
    fn to_ansi_fg(self) -> String {
        match self {
            ColorSpec::Default => String::new(),
            ColorSpec::EightBit(n) => format!("\x1b[38;5;{}m", n),
            ColorSpec::Rgb(r, g, b) => format!("\x1b[38;2;{};{};{}m", r, g, b),
        }
    }

    /// Generate ANSI escape code for background color
    fn to_ansi_bg(self) -> String {
        match self {
            ColorSpec::Default => String::new(),
            ColorSpec::EightBit(n) => format!("\x1b[48;5;{}m", n),
            ColorSpec::Rgb(r, g, b) => format!("\x1b[48;2;{};{};{}m", r, g, b),
        }
    }

    fn is_default(self) -> bool {
        matches!(self, ColorSpec::Default)
    }
}

/// Parse a color value from string
/// Supports:
/// - Named colors: "accent", "dim", "red", etc.
/// - 256-color: "238"
/// - Hex RGB: "#444444" or "#444"
/// - RGB function: "rgb(68,68,68)"
fn parse_color_spec(name: &str) -> ColorSpec {
    let name = name.trim();

    // Check for RGB hex: #RGB or #RRGGBB
    if let Some(hex) = name.strip_prefix('#')
        && let Some((r, g, b)) = parse_hex_color(hex)
    {
        return ColorSpec::Rgb(r, g, b);
    }

    // Check for rgb(r,g,b) syntax
    if let Some(inner) = name.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')'))
        && let Some((r, g, b)) = parse_rgb_func(inner)
    {
        return ColorSpec::Rgb(r, g, b);
    }

    // Check for numeric 256-color
    if let Ok(n) = name.parse::<u8>() {
        return ColorSpec::EightBit(n);
    }

    // Named colors mapped to 256-color approximations
    match name.to_lowercase().as_str() {
        // Default/reset
        "none" | "default" | "reset" => ColorSpec::Default,

        // Theme-like semantic colors (mapped to reasonable 256-color values)
        "accent" | "primary" => ColorSpec::EightBit(39), // Bright blue
        "secondary" => ColorSpec::EightBit(75),          // Light blue
        "tertiary" => ColorSpec::EightBit(141),          // Purple
        "muted" | "quaternary" => ColorSpec::EightBit(245), // Light gray
        "dim" | "dimmed" => ColorSpec::EightBit(240),    // Dark gray

        // Standard colors
        "black" => ColorSpec::EightBit(0),
        "red" | "error" | "warning" => ColorSpec::EightBit(196),
        "green" | "success" | "ok" => ColorSpec::EightBit(82),
        "yellow" => ColorSpec::EightBit(226),
        "blue" => ColorSpec::EightBit(33),
        "magenta" => ColorSpec::EightBit(201),
        "cyan" => ColorSpec::EightBit(51),
        "white" => ColorSpec::EightBit(15),
        "orange" => ColorSpec::EightBit(208),
        "gray" | "grey" => ColorSpec::EightBit(244),
        "pink" => ColorSpec::EightBit(213),
        "purple" => ColorSpec::EightBit(135),

        // Unknown - use default
        _ => ColorSpec::Default,
    }
}

/// Parse hex color: "444444" or "444" -> (r, g, b)
fn parse_hex_color(hex: &str) -> Option<(u8, u8, u8)> {
    match hex.len() {
        3 => {
            // #RGB -> expand to #RRGGBB
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            Some((r, g, b))
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some((r, g, b))
        }
        _ => None,
    }
}

/// Parse "r,g,b" -> (r, g, b)
fn parse_rgb_func(inner: &str) -> Option<(u8, u8, u8)> {
    let parts: Vec<&str> = inner.split(',').collect();
    if parts.len() != 3 {
        return None;
    }
    let r = parts[0].trim().parse::<u8>().ok()?;
    let g = parts[1].trim().parse::<u8>().ok()?;
    let b = parts[2].trim().parse::<u8>().ok()?;
    Some((r, g, b))
}

// ========== STYLE SYSTEM ==========

/// Inline style from #[...] directive
#[derive(Debug, Clone, Default, PartialEq)]
struct InlineStyle {
    fg: ColorSpec,
    bg: ColorSpec,
    bold: bool,
    dim: bool,
    fill: bool,
}

impl InlineStyle {
    /// Generate ANSI escape codes for this style (without reverse - that's handled at line level)
    fn to_ansi(&self) -> String {
        let mut result = String::new();

        // Attributes
        if self.bold {
            result.push_str("\x1b[1m");
        }
        if self.dim {
            result.push_str("\x1b[2m");
        }

        // Colors
        result.push_str(&self.fg.to_ansi_fg());
        result.push_str(&self.bg.to_ansi_bg());

        result
    }

    fn has_any_style(&self) -> bool {
        !self.fg.is_default() || !self.bg.is_default() || self.bold || self.dim || self.fill
    }
}

/// A segment of text with styling
#[derive(Debug, Clone)]
struct StyledSegment {
    text: String,
    style: InlineStyle,
}

impl StyledSegment {
    fn display_width(&self) -> usize {
        self.text.width()
    }
}

/// Collection of styled segments forming a complete styled string
#[derive(Debug, Clone, Default)]
struct StyledText {
    segments: Vec<StyledSegment>,
}

impl StyledText {
    fn new() -> Self {
        Self { segments: vec![] }
    }

    fn push(&mut self, text: String, style: InlineStyle) {
        if !text.is_empty() {
            self.segments.push(StyledSegment { text, style });
        }
    }

    fn display_width(&self) -> usize {
        self.segments.iter().map(|s| s.display_width()).sum()
    }

    /// Render to ANSI-coded string
    fn to_ansi(&self) -> String {
        let mut result = String::new();

        for segment in &self.segments {
            if segment.style.has_any_style() {
                result.push_str("\x1b[0m"); // Reset before applying new style
                result.push_str(&segment.style.to_ansi());
            }
            result.push_str(&segment.text);
        }

        // Reset at end
        if self.segments.iter().any(|s| s.style.has_any_style()) {
            result.push_str("\x1b[0m");
        }

        result
    }

    /// Truncate to fit within max_width display columns
    fn truncate(&self, max_width: usize) -> StyledText {
        if self.display_width() <= max_width {
            return self.clone();
        }

        let mut result = StyledText::new();
        let mut remaining = max_width;

        for segment in &self.segments {
            if remaining == 0 {
                break;
            }

            let seg_width = segment.display_width();
            if seg_width <= remaining {
                result.push(segment.text.clone(), segment.style.clone());
                remaining -= seg_width;
            } else {
                // Truncate this segment
                let mut truncated = String::new();
                let mut width = 0;
                for ch in segment.text.chars() {
                    let ch_width = ch.to_string().width();
                    if width + ch_width > remaining {
                        break;
                    }
                    truncated.push(ch);
                    width += ch_width;
                }
                result.push(truncated, segment.style.clone());
                break;
            }
        }

        result
    }
}

// ========== FORMAT PARSING ==========

/// Token from parsing a tmux-style format string
#[derive(Debug, Clone)]
enum FormatToken {
    /// Style directive: #[fg=color,bg=color,bold,dim]
    Style(InlineStyle),
    /// Variable with optional width: {var} or {=12:var}
    Variable { name: String, width: Option<usize> },
    /// Plain text
    Literal(String),
}

/// Parse a tmux-style format string into tokens
/// Supports: #[fg=color,bg=color,bold,dim], {variable}, {=width:variable}, #{variable}
fn parse_tmux_format(format: &str) -> Vec<FormatToken> {
    let mut tokens = Vec::new();
    let mut chars = format.chars().peekable();
    let mut literal = String::new();

    while let Some(ch) = chars.next() {
        if ch == '#' {
            match chars.peek() {
                Some('[') => {
                    // Flush literal
                    if !literal.is_empty() {
                        tokens.push(FormatToken::Literal(std::mem::take(&mut literal)));
                    }
                    chars.next(); // consume '['
                    // Parse style directive until ']'
                    let mut style_str = String::new();
                    while let Some(&c) = chars.peek() {
                        if c == ']' {
                            chars.next();
                            break;
                        }
                        style_str.push(chars.next().unwrap());
                    }
                    tokens.push(FormatToken::Style(parse_style_directive(&style_str)));
                }
                Some('{') => {
                    // Flush literal
                    if !literal.is_empty() {
                        tokens.push(FormatToken::Literal(std::mem::take(&mut literal)));
                    }
                    chars.next(); // consume '{'
                    let var_token = parse_variable(&mut chars);
                    tokens.push(var_token);
                }
                _ => {
                    literal.push(ch);
                }
            }
        } else if ch == '{' {
            // Flush literal
            if !literal.is_empty() {
                tokens.push(FormatToken::Literal(std::mem::take(&mut literal)));
            }
            let var_token = parse_variable(&mut chars);
            tokens.push(var_token);
        } else {
            literal.push(ch);
        }
    }

    if !literal.is_empty() {
        tokens.push(FormatToken::Literal(literal));
    }

    tokens
}

/// Parse style directive content: "fg=color,bg=color,bold,dim"
fn parse_style_directive(content: &str) -> InlineStyle {
    let mut style = InlineStyle::default();

    for part in content.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }

        if let Some(color_str) = part.strip_prefix("fg=") {
            style.fg = parse_color_spec(color_str);
        } else if let Some(color_str) = part.strip_prefix("bg=") {
            style.bg = parse_color_spec(color_str);
        } else if part == "bold" {
            style.bold = true;
        } else if part == "dim" {
            style.dim = true;
        } else if part == "fill" {
            style.fill = true;
        } else if part == "default" || part == "none" || part == "reset" {
            style = InlineStyle::default();
        }
    }

    style
}

/// Parse variable content after '{': "var}" or "=12:var}"
fn parse_variable(chars: &mut std::iter::Peekable<std::str::Chars>) -> FormatToken {
    let mut content = String::new();
    while let Some(&c) = chars.peek() {
        if c == '}' {
            chars.next();
            break;
        }
        content.push(chars.next().unwrap());
    }

    // Check for width specifier: =12:varname
    if let Some(rest) = content.strip_prefix('=')
        && let Some(colon_pos) = rest.find(':')
    {
        let width_str = &rest[..colon_pos];
        let var_name = &rest[colon_pos + 1..];
        if let Ok(width) = width_str.parse::<usize>() {
            return FormatToken::Variable {
                name: var_name.to_string(),
                width: Some(width),
            };
        }
    }

    FormatToken::Variable {
        name: content,
        width: None,
    }
}

/// Parse a styled string like "#[fg=240]│" into StyledText
fn parse_styled_string(s: &str) -> StyledText {
    let tokens = parse_tmux_format(s);
    let mut result = StyledText::new();
    let mut current_style = InlineStyle::default();

    for token in tokens {
        match token {
            FormatToken::Style(style) => {
                current_style = style;
            }
            FormatToken::Literal(text) => {
                result.push(text, current_style.clone());
            }
            FormatToken::Variable { name, .. } => {
                // Variables in border strings are not expanded, treat as literal
                result.push(format!("{{{}}}", name), current_style.clone());
            }
        }
    }

    result
}

// ========== CONFIGURATION ==========

/// Styling configuration for tab labels
#[derive(Clone)]
struct StyleConfig {
    format: String,
    format_active: String,
    pane_format: String,
    pane_format_active: String,
    overflow_above: String,
    overflow_below: String,
    indicator_active: String,
    indicator_fullscreen: String,
    indicator_sync: String,
    padding_top: usize,
    border: String,
    max_name_length: usize,
    start_index: usize,
    show_panes: bool,
    show_plugin_panes: bool,
    activity_format: String,
}

impl Default for StyleConfig {
    fn default() -> Self {
        Self {
            format: "#[fg=muted]{index}:{name}".to_string(),
            format_active: "#[bold,fg=accent]{index}:{name} {indicators}".to_string(),
            pane_format: "#[fg=dim]  └ {title}".to_string(),
            pane_format_active: "#[bold,fg=accent]  └ {title} *".to_string(),
            overflow_above: "  ^ +{count}".to_string(),
            overflow_below: "  v +{count}".to_string(),
            indicator_active: "*".to_string(),
            indicator_fullscreen: "Z".to_string(),
            indicator_sync: "S".to_string(),
            max_name_length: 20,
            padding_top: 0,
            border: String::new(),
            start_index: 1,
            show_panes: true,
            show_plugin_panes: false,
            activity_format: "#[fg=dim]{activity}".to_string(),
        }
    }
}

#[derive(Clone, Copy)]
enum RowTarget {
    Tab(u32),
    Pane(PaneId, u32),
}

// ========== PLUGIN STATE ==========

#[derive(Default)]
struct State {
    tabs: Vec<TabInfo>,
    active_tab_idx: usize,
    mode_info: ModeInfo,
    pane_manifest: PaneManifest,
    style: StyleConfig,
    last_rows: usize,
    permissions_granted: bool,
    is_selectable: bool,
    pending_events: Vec<Event>,
    row_targets: Vec<Option<RowTarget>>,
    activity: BTreeMap<String, activity::Activity>,
    own_session: String,
}

register_plugin!(State);

impl ZellijPlugin for State {
    fn load(&mut self, configuration: BTreeMap<String, String>) {
        // Parse style configuration
        if let Some(v) = configuration.get("format") {
            self.style.format = v.clone();
        }
        if let Some(v) = configuration.get("format_active") {
            self.style.format_active = v.clone();
        }
        if let Some(v) = configuration.get("pane_format") {
            self.style.pane_format = v.clone();
        }
        if let Some(v) = configuration.get("pane_format_active") {
            self.style.pane_format_active = v.clone();
        }
        if let Some(v) = configuration.get("show_panes") {
            self.style.show_panes = matches!(v.as_str(), "true" | "1" | "yes");
        }
        if let Some(v) = configuration.get("show_plugin_panes") {
            self.style.show_plugin_panes = matches!(v.as_str(), "true" | "1" | "yes");
        }
        if let Some(v) = configuration.get("overflow_above") {
            self.style.overflow_above = v.clone();
        }
        if let Some(v) = configuration.get("overflow_below") {
            self.style.overflow_below = v.clone();
        }
        if let Some(v) = configuration.get("indicator_active") {
            self.style.indicator_active = v.clone();
        }
        if let Some(v) = configuration.get("indicator_fullscreen") {
            self.style.indicator_fullscreen = v.clone();
        }
        if let Some(v) = configuration.get("indicator_sync") {
            self.style.indicator_sync = v.clone();
        }
        if let Some(v) = configuration.get("max_name_length")
            && let Ok(n) = v.parse::<usize>()
        {
            self.style.max_name_length = n;
        }
        if let Some(v) = configuration.get("padding_top")
            && let Ok(n) = v.parse::<usize>()
        {
            self.style.padding_top = n;
        }
        if let Some(v) = configuration.get("border") {
            self.style.border = v.clone();
        } else if let Some(v) = configuration.get("border_char") {
            self.style.border = v.clone();
        }
        if let Some(v) = configuration.get("start_index")
            && let Ok(n) = v.parse::<usize>()
        {
            self.style.start_index = n;
        }
        if let Some(v) = configuration.get("activity_format") {
            self.style.activity_format = v.clone();
        }

        request_permission(&[
            PermissionType::ReadApplicationState,
            PermissionType::ChangeApplicationState,
        ]);

        subscribe(&[
            EventType::TabUpdate,
            EventType::PaneUpdate,
            EventType::ModeUpdate,
            EventType::Mouse,
            EventType::PermissionRequestResult,
            EventType::SessionUpdate,
        ]);
    }

    fn update(&mut self, event: Event) -> bool {
        let mut should_render = false;

        if let Event::PermissionRequestResult(status) = event {
            if status == PermissionStatus::Granted {
                self.permissions_granted = true;
                self.is_selectable = false;
                set_selectable(false);

                while !self.pending_events.is_empty() {
                    let cached_event = self.pending_events.remove(0);
                    self.update(cached_event);
                }
                should_render = true;
            }
            return should_render;
        }

        if !self.permissions_granted {
            self.pending_events.push(event);
            return false;
        }

        match event {
            Event::PermissionRequestResult(_) => {}
            Event::ModeUpdate(mode_info) => {
                if self.mode_info != mode_info {
                    should_render = true;
                }
                self.mode_info = mode_info;
            }
            Event::TabUpdate(tabs) => {
                let active_tab_index = tabs.iter().position(|t| t.active).unwrap_or(0);
                let active_tab_idx = active_tab_index + 1;
                if self.active_tab_idx != active_tab_idx || self.tabs != tabs {
                    should_render = true;
                }
                self.active_tab_idx = active_tab_idx;
                self.tabs = tabs;
            }
            Event::PaneUpdate(pane_manifest) => {
                self.pane_manifest = pane_manifest;
                should_render = true;
            }
            Event::Mouse(me) => match me {
                Mouse::LeftClick(row, _col) => {
                    let row = row as usize;
                    match self.row_targets.get(row).copied().flatten() {
                        Some(RowTarget::Tab(idx)) => switch_tab_to(idx),
                        Some(RowTarget::Pane(pane_id, tab_idx)) => {
                            if tab_idx != self.active_tab_idx as u32 {
                                switch_tab_to(tab_idx);
                            }
                            focus_pane_with_id(pane_id, false, false);
                        }
                        None => {
                            if let Some(idx) = self.get_tab_at_row(row) {
                                switch_tab_to(idx as u32);
                            }
                        }
                    }
                }
                Mouse::ScrollUp(_) => {
                    let prev_tab = max(self.active_tab_idx.saturating_sub(1), 1);
                    switch_tab_to(prev_tab as u32);
                }
                Mouse::ScrollDown(_) => {
                    let next_tab = min(self.active_tab_idx + 1, self.tabs.len());
                    switch_tab_to(next_tab as u32);
                }
                _ => {}
            },
            Event::SessionUpdate(sessions, _) => {
                if let Some(s) = sessions.iter().find(|s| s.is_current_session)
                    && self.own_session != s.name
                {
                    self.own_session = s.name.clone();
                    should_render = true;
                }
            }
            _ => {}
        }
        should_render
    }

    fn pipe(&mut self, pipe_message: PipeMessage) -> bool {
        match pipe_message.name.as_str() {
            "set_selectable" => {
                match pipe_message.payload.as_deref() {
                    Some("true") => {
                        self.is_selectable = true;
                        set_selectable(true);
                    }
                    Some("false") => {
                        self.is_selectable = false;
                        set_selectable(false);
                    }
                    _ => {}
                }
                false
            }
            "toggle_selectable" => {
                self.is_selectable = !self.is_selectable;
                set_selectable(self.is_selectable);
                false
            }
            "activity" => {
                if let Some(payload) = pipe_message.payload.as_deref()
                    && let Some((zsession, name, pane_id, act)) = activity::parse_activity(payload)
                {
                    let key = match pane_id {
                        Some(pid) => activity_key_by_pane_id(&zsession, pid),
                        None => activity_key_by_name(&zsession, &name),
                    };
                    self.activity.insert(key, act);
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    fn render(&mut self, rows: usize, cols: usize) {
        self.last_rows = rows;

        if !self.permissions_granted || self.tabs.is_empty() {
            return;
        }

        self.render_vertical(rows, cols);
    }
}

impl State {
    fn get_focused_pane_title(&self, tab_position: usize) -> Option<String> {
        if let Some(panes) = self.pane_manifest.panes.get(&tab_position) {
            for pane in panes {
                if pane.is_focused && !pane.is_plugin {
                    let title = &pane.title;
                    if title.starts_with("Pane #") || title.starts_with("Tab #") || title.is_empty()
                    {
                        return None;
                    }
                    return Some(title.clone());
                }
            }
        }
        None
    }

    /// The focused non-plugin pane's unique id for a tab, if any. Unlike the
    /// pane title (which multiple panes running the same command can share),
    /// this is guaranteed unique within the session, so it's the preferred
    /// way to match an activity payload to the tab it belongs to.
    fn get_focused_pane_id(&self, tab_position: usize) -> Option<u32> {
        self.pane_manifest
            .panes
            .get(&tab_position)?
            .iter()
            .find(|pane| pane.is_focused && !pane.is_plugin)
            .map(|pane| pane.id)
    }

    /// The activity map key(s) that could apply to a tab: a pane-id-based key
    /// (preferred, when the focused pane is known) and a title/name-based key
    /// (fallback, for producers that don't send a pane id).
    fn activity_keys_for_tab(&self, tab: &TabInfo) -> (Option<String>, String) {
        let pid_key = self
            .get_focused_pane_id(tab.position)
            .map(|pid| activity_key_by_pane_id(&self.own_session, pid));
        let pane = self
            .get_focused_pane_title(tab.position)
            .map(|t| norm_session_name(&t))
            .unwrap_or_else(|| norm_session_name(&tab.name));
        let name_key = format!("{}\u{1}{}", self.own_session, pane);
        (pid_key, name_key)
    }

    fn expand_overflow_format(&self, format: &str, count: usize) -> String {
        format.replace("{count}", &count.to_string())
    }

    /// Expand a tmux-style format string with tab info, returning styled text
    fn expand_tmux_format(&self, format: &str, tab: &TabInfo, index: usize) -> StyledText {
        let tokens = parse_tmux_format(format);
        let mut result = StyledText::new();
        let mut current_style = InlineStyle::default();

        // Get focused pane title for this tab
        let pane_title = self
            .get_focused_pane_title(tab.position)
            .or_else(|| {
                if !tab.name.starts_with("Tab #") {
                    Some(tab.name.clone())
                } else {
                    None
                }
            })
            .unwrap_or_else(|| "...".to_string());

        // Build indicators string
        let mut indicators = String::new();
        if tab.is_fullscreen_active {
            indicators.push_str(&self.style.indicator_fullscreen);
        }
        if tab.is_sync_panes_active {
            indicators.push_str(&self.style.indicator_sync);
        }
        if tab.active {
            indicators.push_str(&self.style.indicator_active);
        }

        for token in tokens {
            match token {
                FormatToken::Style(style) => {
                    current_style = style;
                }
                FormatToken::Variable { name, width } => {
                    let value = match name.as_str() {
                        "index" | "i" => index.to_string(),
                        "name" | "n" => {
                            if tab.active
                                && self.mode_info.mode == InputMode::RenameTab
                                && tab.name.is_empty()
                            {
                                "Enter name...".to_string()
                            } else if !tab.name.starts_with("Tab #") && !tab.name.is_empty() {
                                tab.name.clone()
                            } else {
                                pane_title.clone()
                            }
                        }
                        "title" | "t" | "pane_title" => pane_title.clone(),
                        "indicators" => indicators.clone(),
                        "fullscreen" => {
                            if tab.is_fullscreen_active {
                                self.style.indicator_fullscreen.clone()
                            } else {
                                String::new()
                            }
                        }
                        "sync" => {
                            if tab.is_sync_panes_active {
                                self.style.indicator_sync.clone()
                            } else {
                                String::new()
                            }
                        }
                        "active" => {
                            if tab.active {
                                self.style.indicator_active.clone()
                            } else {
                                String::new()
                            }
                        }
                        _ => format!("{{{}}}", name),
                    };

                    let text = if let Some(w) = width {
                        truncate_string(&value, w)
                    } else {
                        truncate_string(&value, self.style.max_name_length)
                    };

                    result.push(text, current_style.clone());
                }
                FormatToken::Literal(text) => {
                    result.push(text, current_style.clone());
                }
            }
        }

        result
    }

    /// Build a complete line with content, padding, and border
    fn build_line(&self, content: &StyledText, cols: usize, is_selected: bool) -> String {
        let border = parse_styled_string(&self.style.border);
        let border_width = border.display_width();

        let effective_cols = cols.saturating_sub(border_width);

        // Truncate content if it exceeds available width to prevent wrapping
        let content = content.truncate(effective_cols);
        let content_width = content.display_width();
        let padding_needed = effective_cols.saturating_sub(content_width);

        let mut line = String::new();

        // Check if any segment has fill attribute - fills entire row with bg color
        let has_fill = is_selected && content.segments.iter().any(|s| s.style.fill);

        if has_fill {
            // Fill mode: use reverse video with swapped colors so bg fills the row
            // User writes #[bg=236,fill] -> we swap to fg=236 -> reverse makes displayed bg=236
            line.push_str("\x1b[7m");

            for segment in &content.segments {
                // Swap fg and bg for reverse video
                let mut swapped_style = segment.style.clone();
                std::mem::swap(&mut swapped_style.fg, &mut swapped_style.bg);
                swapped_style.fill = false; // Don't need fill flag in output

                if swapped_style.has_any_style() {
                    line.push_str("\x1b[0m\x1b[7m"); // Reset and re-apply reverse
                    line.push_str(&swapped_style.to_ansi());
                }
                line.push_str(&segment.text);
            }

            if padding_needed > 0 {
                line.push_str(&" ".repeat(padding_needed));
            }

            line.push_str("\x1b[0m");
        } else {
            // Normal rendering - bg colors only apply to text, not padding
            line.push_str(&content.to_ansi());

            if padding_needed > 0 {
                line.push_str(&" ".repeat(padding_needed));
            }
        }

        // Add border (not affected by selection)
        if border_width > 0 {
            line.push_str(&border.to_ansi());
        }

        line
    }

    /// Build a line with just the border (for empty rows)
    fn build_empty_line(&self, cols: usize) -> String {
        let border = parse_styled_string(&self.style.border);
        let border_width = border.display_width();

        if border_width == 0 {
            return " ".repeat(cols);
        }

        let effective_cols = cols.saturating_sub(border_width);
        let mut line = " ".repeat(effective_cols);
        line.push_str(&border.to_ansi());
        line
    }

    /// Drop activity entries that no longer match any current tab's focused
    /// pane (by id, or by title/tab-name for older producers). Without this,
    /// self.activity grows without bound over a long session as commands
    /// come and go.
    fn prune_stale_activity(&mut self) {
        let mut live_keys: std::collections::HashSet<String> = std::collections::HashSet::new();
        for tab in &self.tabs {
            let (pid_key, name_key) = self.activity_keys_for_tab(tab);
            if let Some(pid_key) = pid_key {
                live_keys.insert(pid_key);
            }
            live_keys.insert(name_key);
        }
        self.activity.retain(|k, _| live_keys.contains(k));
    }

    fn active_tab_panes(&self) -> Vec<PaneInfo> {
        if !self.style.show_panes {
            return Vec::new();
        }
        let active_index = self.active_tab_idx.saturating_sub(1);
        let Some(tab) = self.tabs.get(active_index) else {
            return Vec::new();
        };
        let Some(panes) = self.pane_manifest.panes.get(&tab.position) else {
            return Vec::new();
        };
        let mut panes: Vec<PaneInfo> = panes
            .iter()
            .filter(|p| self.style.show_plugin_panes || !p.is_plugin)
            .cloned()
            .collect();
        panes.sort_by_key(|p| (p.is_plugin, p.id));
        panes
    }

    fn expand_pane_format(&self, format: &str, pane: &PaneInfo, index: usize) -> StyledText {
        let tokens = parse_tmux_format(format);
        let mut result = StyledText::new();
        let mut current_style = InlineStyle::default();

        let title = if pane.title.is_empty() {
            format!("Pane #{}", pane.id)
        } else {
            pane.title.clone()
        };

        for token in tokens {
            match token {
                FormatToken::Style(style) => current_style = style,
                FormatToken::Variable { name, width } => {
                    let value = match name.as_str() {
                        "index" | "i" => index.to_string(),
                        "title" | "t" | "name" | "n" | "pane_title" => title.clone(),
                        "id" => pane.id.to_string(),
                        _ => format!("{{{}}}", name),
                    };
                    let text = if let Some(w) = width {
                        truncate_string(&value, w)
                    } else {
                        truncate_string(&value, self.style.max_name_length)
                    };
                    result.push(text, current_style.clone());
                }
                FormatToken::Literal(text) => {
                    result.push(text, current_style.clone());
                }
            }
        }
        result
    }

    fn render_vertical(&mut self, rows: usize, cols: usize) {
        self.prune_stale_activity();

        let top_padding = self.style.padding_top;
        let active_panes = self.active_tab_panes();
        let pane_rows = active_panes.len();

        // Reserve rows for panes so the visible-tab calculation accounts for them.
        let available_rows = rows.saturating_sub(top_padding).saturating_sub(pane_rows);

        let tab_count = self.tabs.len();
        let active_index = self.active_tab_idx.saturating_sub(1);

        let (start_index, end_index, tabs_above, tabs_below) =
            calculate_visible_range(tab_count, available_rows, active_index);

        let mut lines: Vec<String> = Vec::with_capacity(rows);
        let mut targets: Vec<Option<RowTarget>> = Vec::with_capacity(rows);

        for _ in 0..top_padding {
            lines.push(self.build_empty_line(cols));
            targets.push(None);
        }

        if tabs_above > 0 {
            let indicator_text =
                self.expand_overflow_format(&self.style.overflow_above, tabs_above);
            let styled = parse_styled_string(&indicator_text);
            lines.push(self.build_line(&styled, cols, false));
            targets.push(None);
        }

        for i in start_index..end_index {
            if lines.len() >= rows {
                break;
            }
            if let Some(tab) = self.tabs.get(i).cloned() {
                let is_active = tab.active;
                let format = if is_active {
                    &self.style.format_active
                } else {
                    &self.style.format
                };

                let styled = self.expand_tmux_format(format, &tab, i + self.style.start_index);
                lines.push(self.build_line(&styled, cols, is_active));
                targets.push(Some(RowTarget::Tab((i + 1) as u32)));

                let (pid_key, name_key) = self.activity_keys_for_tab(&tab);
                let act = pid_key
                    .as_ref()
                    .and_then(|k| self.activity.get(k))
                    .or_else(|| self.activity.get(&name_key));
                if let Some(act) = act {
                    for arow in activity::render_activity(act, cols) {
                        if lines.len() >= rows {
                            break;
                        }
                        let arendered = self.style.activity_format.replace("{activity}", &arow);
                        let astyled = parse_styled_string(&arendered);
                        lines.push(self.build_line(&astyled, cols, false));
                        targets.push(None);
                    }
                }

                if is_active && pane_rows > 0 {
                    for (p_idx, pane) in active_panes.iter().enumerate() {
                        let pane_format = if pane.is_focused {
                            &self.style.pane_format_active
                        } else {
                            &self.style.pane_format
                        };
                        let styled = self.expand_pane_format(
                            pane_format,
                            pane,
                            p_idx + self.style.start_index,
                        );
                        lines.push(self.build_line(&styled, cols, pane.is_focused));
                        let pane_id = if pane.is_plugin {
                            PaneId::Plugin(pane.id)
                        } else {
                            PaneId::Terminal(pane.id)
                        };
                        targets.push(Some(RowTarget::Pane(pane_id, (i + 1) as u32)));
                    }
                }
            }
        }

        if tabs_below > 0 {
            let indicator_text =
                self.expand_overflow_format(&self.style.overflow_below, tabs_below);
            let styled = parse_styled_string(&indicator_text);
            lines.push(self.build_line(&styled, cols, false));
            targets.push(None);
        }

        while lines.len() < rows {
            lines.push(self.build_empty_line(cols));
            targets.push(None);
        }

        self.row_targets = targets;

        for (i, line) in lines.iter().enumerate() {
            if i < lines.len() - 1 {
                println!("{}\x1b[m", line);
            } else {
                print!("{}\x1b[m", line);
            }
        }
    }

    fn get_tab_at_row(&self, row: usize) -> Option<usize> {
        if self.tabs.is_empty() {
            return None;
        }

        let tab_count = self.tabs.len();
        let active_index = self.active_tab_idx.saturating_sub(1);

        let (start_index, end_index, tabs_above, _tabs_below) =
            calculate_visible_range(tab_count, self.last_rows, active_index);

        let content_start_row = if tabs_above > 0 { 1 } else { 0 };

        if tabs_above > 0 && row == 0 {
            let target = start_index.saturating_sub(1);
            return Some(target + 1);
        }

        let row_in_content = row.saturating_sub(content_start_row);
        let clicked_tab_index = start_index + row_in_content;

        if clicked_tab_index < end_index && clicked_tab_index < tab_count {
            return Some(clicked_tab_index + 1);
        }

        if row_in_content >= end_index - start_index {
            let target = end_index.min(tab_count.saturating_sub(1));
            return Some(target + 1);
        }

        None
    }
}

fn calculate_visible_range(
    tab_count: usize,
    available_rows: usize,
    active_index: usize,
) -> (usize, usize, usize, usize) {
    if tab_count == 0 {
        return (0, 0, 0, 0);
    }

    if tab_count <= available_rows {
        return (0, tab_count, 0, 0);
    }

    let max_visible = available_rows.saturating_sub(2);
    if max_visible == 0 {
        return (0, 0, tab_count, 0);
    }

    let mut start_index = active_index;
    let mut end_index = active_index + 1;
    let mut room_left = max_visible.saturating_sub(1);
    let mut alternate = false;

    while room_left > 0 {
        if !alternate && start_index > 0 {
            start_index -= 1;
            room_left -= 1;
        } else if alternate && end_index < tab_count {
            end_index += 1;
            room_left -= 1;
        } else if start_index > 0 {
            start_index -= 1;
            room_left -= 1;
        } else if end_index < tab_count {
            end_index += 1;
            room_left -= 1;
        } else {
            break;
        }
        alternate = !alternate;
    }

    (
        start_index,
        end_index,
        start_index,
        tab_count.saturating_sub(end_index),
    )
}

fn norm_session_name(s: &str) -> String {
    let t = s.trim_start();
    let mut chars = t.chars();
    if let Some(first) = chars.clone().next()
        && !first.is_alphanumeric()
    {
        return chars
            .by_ref()
            .skip(1)
            .collect::<String>()
            .trim_start()
            .to_string();
    }
    t.to_string()
}

/// Activity map key for a payload identified by pane id. Preferred over
/// `activity_key_by_name` because pane ids are unique within a session,
/// whereas pane titles can collide when multiple panes run the same command.
fn activity_key_by_pane_id(zsession: &str, pane_id: u32) -> String {
    format!("{}\u{1}pid:{}", zsession, pane_id)
}

/// Activity map key for a payload identified by name (title/tab-name match).
fn activity_key_by_name(zsession: &str, name: &str) -> String {
    format!("{}\u{1}{}", zsession, norm_session_name(name))
}

fn truncate_string(s: &str, max_width: usize) -> String {
    if s.width() <= max_width {
        return s.to_string();
    }

    if max_width <= 3 {
        return ".".repeat(max_width);
    }

    let mut truncated = String::new();
    let mut width = 0;
    for ch in s.chars() {
        let ch_width = ch.to_string().width();
        if width + ch_width + 3 > max_width {
            truncated.push_str("...");
            break;
        }
        truncated.push(ch);
        width += ch_width;
    }
    truncated
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---------- fixtures ----------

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

    // ---------- color & style parsing ----------

    #[test]
    fn color_spec_ansi_codes() {
        assert_eq!(ColorSpec::Default.to_ansi_fg(), "");
        assert_eq!(ColorSpec::EightBit(240).to_ansi_fg(), "\x1b[38;5;240m");
        assert_eq!(ColorSpec::Rgb(1, 2, 3).to_ansi_bg(), "\x1b[48;2;1;2;3m");
    }

    #[test]
    fn parse_color_spec_hex() {
        assert_eq!(parse_color_spec("#444444"), ColorSpec::Rgb(68, 68, 68));
        assert_eq!(parse_color_spec("#f00"), ColorSpec::Rgb(255, 0, 0));
        assert_eq!(parse_color_spec("#zzzzzz"), ColorSpec::Default);
        assert_eq!(parse_color_spec("#12"), ColorSpec::Default);
    }

    #[test]
    fn parse_color_spec_rgb_func() {
        assert_eq!(
            parse_color_spec("rgb(68, 68, 68)"),
            ColorSpec::Rgb(68, 68, 68)
        );
        assert_eq!(parse_color_spec("rgb(1,2)"), ColorSpec::Default);
        assert_eq!(parse_color_spec("rgb(300,0,0)"), ColorSpec::Default);
    }

    #[test]
    fn parse_color_spec_numeric_and_named() {
        assert_eq!(parse_color_spec("238"), ColorSpec::EightBit(238));
        assert_eq!(parse_color_spec("accent"), ColorSpec::EightBit(39));
        assert_eq!(parse_color_spec("RED"), ColorSpec::EightBit(196));
        assert_eq!(parse_color_spec("bogus"), ColorSpec::Default);
        assert_eq!(parse_color_spec("none"), ColorSpec::Default);
    }

    #[test]
    fn style_directive_parses_attributes() {
        let s = parse_style_directive("fg=#ff0000, bg=238, bold, dim, fill");
        assert_eq!(s.fg, ColorSpec::Rgb(255, 0, 0));
        assert_eq!(s.bg, ColorSpec::EightBit(238));
        assert!(s.bold && s.dim && s.fill);
    }

    #[test]
    fn style_directive_reset_clears() {
        let s = parse_style_directive("bold,fg=red,reset");
        assert_eq!(s, InlineStyle::default());
        assert!(!s.has_any_style());
    }

    #[test]
    fn inline_style_ansi_output() {
        let s = parse_style_directive("bold,fg=196");
        let ansi = s.to_ansi();
        assert!(ansi.contains("\x1b[1m"));
        assert!(ansi.contains("\x1b[38;5;196m"));
    }

    // ---------- format parsing ----------

    #[test]
    fn tmux_format_parses_mixed_tokens() {
        let tokens = parse_tmux_format("pre #[fg=red]{name} post {=4:index}");
        assert!(matches!(tokens[0], FormatToken::Literal(ref t) if t == "pre "));
        assert!(matches!(tokens[1], FormatToken::Style(_)));
        assert!(matches!(tokens[2], FormatToken::Variable { ref name, width: None } if name == "name"));
        assert!(matches!(tokens[3], FormatToken::Literal(ref t) if t == " post "));
        assert!(matches!(tokens[4], FormatToken::Variable { ref name, width: Some(4) } if name == "index"));
    }

    #[test]
    fn tmux_format_hash_prefixed_variable() {
        let tokens = parse_tmux_format("#{name}");
        assert_eq!(tokens.len(), 1);
        assert!(matches!(tokens[0], FormatToken::Variable { ref name, .. } if name == "name"));
    }

    #[test]
    fn tmux_format_bare_hash_is_literal() {
        let tokens = parse_tmux_format("a#b");
        assert_eq!(tokens.len(), 1);
        assert!(matches!(tokens[0], FormatToken::Literal(ref t) if t == "a#b"));
    }

    #[test]
    fn parse_styled_string_applies_style() {
        let st = parse_styled_string("#[fg=240]x#[reset]y");
        assert_eq!(st.segments.len(), 2);
        assert_eq!(st.segments[0].style.fg, ColorSpec::EightBit(240));
        assert_eq!(st.segments[1].style, InlineStyle::default());
    }

    // ---------- StyledText ----------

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

    // ---------- small helpers ----------

    #[test]
    fn truncate_string_behaviour() {
        assert_eq!(truncate_string("short", 10), "short");
        assert_eq!(truncate_string("a-long-name", 6), "a-l...");
        assert_eq!(truncate_string("abc", 2), "..");
        assert_eq!(truncate_string("ab", 3), "ab");
    }

    #[test]
    fn norm_session_name_strips_leading_symbol() {
        assert_eq!(norm_session_name("dev"), "dev");
        assert_eq!(norm_session_name("⚙ agent"), "agent");
        assert_eq!(norm_session_name("  spaced"), "spaced");
    }

    #[test]
    fn activity_keys_format() {
        assert_eq!(
            activity_key_by_pane_id("sess", 7),
            "sess\u{1}pid:7"
        );
        assert_eq!(
            activity_key_by_name("sess", "⚙ fix"),
            "sess\u{1}fix"
        );
    }

    #[test]
    fn expand_overflow_format_replaces_count() {
        let mut s = granted_state();
        s.style.overflow_above = "  ^ +{count} more".to_string();
        assert_eq!(s.expand_overflow_format(&s.style.overflow_above, 3), "  ^ +3 more");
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

    // ---------- pane helpers ----------

    fn manifest_with(position: usize, panes: Vec<PaneInfo>) -> PaneManifest {
        let mut m = PaneManifest::default();
        m.panes.insert(position, panes);
        m
    }

    #[test]
    fn focused_pane_title_skips_plugins_and_placeholders() {
        let mut s = granted_state();
        s.pane_manifest = manifest_with(
            0,
            vec![
                pane(1, "agent", true, true),           // plugin focused - skipped
                pane(2, "Pane #2", false, true),        // placeholder title -> None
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

    // ---------- format expansion ----------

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
        assert_eq!(s.expand_tmux_format("{=8:name}", &t, 1).to_ansi(), "veryl...");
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

    // ---------- activity pruning ----------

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
        let payload = r#"{"zsession":"sess","name":"job","pane_id":7,"todos":[{"status":"pending","text":"t"}]}"#;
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
        s.tabs = (0..10).map(|i| tab(i, &format!("t{}", i), i == 5)).collect();
        s.active_tab_idx = 6;
        s.last_rows = 5;
        assert!(s.get_tab_at_row(0).is_some());
    }
}

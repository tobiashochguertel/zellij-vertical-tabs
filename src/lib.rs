use std::cmp::{max, min};
use std::collections::BTreeMap;
use unicode_width::UnicodeWidthStr;
use zellij_tile::prelude::*;

// ========== COLOR SYSTEM ==========

/// Color specification supporting default, 256-color, and RGB
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ColorSpec {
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
    pub fn to_ansi_fg(self) -> String {
        match self {
            ColorSpec::Default => String::new(),
            ColorSpec::EightBit(n) => format!("\x1b[38;5;{}m", n),
            ColorSpec::Rgb(r, g, b) => format!("\x1b[38;2;{};{};{}m", r, g, b),
        }
    }

    /// Generate ANSI escape code for background color
    pub fn to_ansi_bg(self) -> String {
        match self {
            ColorSpec::Default => String::new(),
            ColorSpec::EightBit(n) => format!("\x1b[48;5;{}m", n),
            ColorSpec::Rgb(r, g, b) => format!("\x1b[48;2;{};{};{}m", r, g, b),
        }
    }

    pub fn is_default(self) -> bool {
        matches!(self, ColorSpec::Default)
    }
}

/// Parse a color value from string
/// Supports:
/// - Named colors: "accent", "dim", "red", etc.
/// - 256-color: "238"
/// - Hex RGB: "#444444" or "#444"
/// - RGB function: "rgb(68,68,68)"
pub fn parse_color_spec(name: &str) -> ColorSpec {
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
pub fn parse_hex_color(hex: &str) -> Option<(u8, u8, u8)> {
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
pub fn parse_rgb_func(inner: &str) -> Option<(u8, u8, u8)> {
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
pub struct InlineStyle {
    pub fg: ColorSpec,
    pub bg: ColorSpec,
    pub bold: bool,
    pub dim: bool,
    pub fill: bool,
}

impl InlineStyle {
    /// Generate ANSI escape codes for this style (without reverse - that's handled at line level)
    pub fn to_ansi(&self) -> String {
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

    pub fn has_any_style(&self) -> bool {
        !self.fg.is_default() || !self.bg.is_default() || self.bold || self.dim || self.fill
    }
}

/// A segment of text with styling
#[derive(Debug, Clone)]
pub struct StyledSegment {
    pub text: String,
    pub style: InlineStyle,
}

impl StyledSegment {
    pub fn display_width(&self) -> usize {
        self.text.width()
    }
}

/// Collection of styled segments forming a complete styled string
#[derive(Debug, Clone, Default)]
pub struct StyledText {
    pub segments: Vec<StyledSegment>,
}

impl StyledText {
    pub fn new() -> Self {
        Self { segments: vec![] }
    }

    pub fn push(&mut self, text: String, style: InlineStyle) {
        if !text.is_empty() {
            self.segments.push(StyledSegment { text, style });
        }
    }

    pub fn display_width(&self) -> usize {
        self.segments.iter().map(|s| s.display_width()).sum()
    }

    /// Render to ANSI-coded string
    pub fn to_ansi(&self) -> String {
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
    pub fn truncate(&self, max_width: usize) -> StyledText {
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
pub enum FormatToken {
    /// Style directive: #[fg=color,bg=color,bold,dim]
    Style(InlineStyle),
    /// Variable with optional width: {var} or {=12:var}
    Variable { name: String, width: Option<usize> },
    /// Plain text
    Literal(String),
}

/// Parse a tmux-style format string into tokens
/// Supports: #[fg=color,bg=color,bold,dim], {variable}, {=width:variable}, #{variable}
pub fn parse_tmux_format(format: &str) -> Vec<FormatToken> {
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
pub fn parse_style_directive(content: &str) -> InlineStyle {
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
pub fn parse_variable(chars: &mut std::iter::Peekable<std::str::Chars>) -> FormatToken {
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
pub fn parse_styled_string(s: &str) -> StyledText {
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
pub struct StyleConfig {
    pub format: String,
    pub format_active: String,
    pub pane_format: String,
    pub pane_format_active: String,
    pub overflow_above: String,
    pub overflow_below: String,
    pub indicator_active: String,
    pub indicator_fullscreen: String,
    pub indicator_sync: String,
    pub padding_top: usize,
    pub border: String,
    pub max_name_length: usize,
    pub start_index: usize,
    pub show_panes: bool,
    pub show_plugin_panes: bool,
    pub activity_format: String,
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

pub fn apply_style_configuration(
    style: &mut StyleConfig,
    configuration: &BTreeMap<String, String>,
) {
    if let Some(v) = configuration.get("format") {
        style.format = v.clone();
    }
    if let Some(v) = configuration.get("format_active") {
        style.format_active = v.clone();
    }
    if let Some(v) = configuration.get("pane_format") {
        style.pane_format = v.clone();
    }
    if let Some(v) = configuration.get("pane_format_active") {
        style.pane_format_active = v.clone();
    }
    if let Some(v) = configuration.get("show_panes") {
        style.show_panes = matches!(v.as_str(), "true" | "1" | "yes");
    }
    if let Some(v) = configuration.get("show_plugin_panes") {
        style.show_plugin_panes = matches!(v.as_str(), "true" | "1" | "yes");
    }
    if let Some(v) = configuration.get("overflow_above") {
        style.overflow_above = v.clone();
    }
    if let Some(v) = configuration.get("overflow_below") {
        style.overflow_below = v.clone();
    }
    if let Some(v) = configuration.get("indicator_active") {
        style.indicator_active = v.clone();
    }
    if let Some(v) = configuration.get("indicator_fullscreen") {
        style.indicator_fullscreen = v.clone();
    }
    if let Some(v) = configuration.get("indicator_sync") {
        style.indicator_sync = v.clone();
    }
    if let Some(v) = configuration.get("max_name_length")
        && let Ok(n) = v.parse::<usize>()
    {
        style.max_name_length = n;
    }
    if let Some(v) = configuration.get("padding_top")
        && let Ok(n) = v.parse::<usize>()
    {
        style.padding_top = n;
    }
    if let Some(v) = configuration.get("border") {
        style.border = v.clone();
    } else if let Some(v) = configuration.get("border_char") {
        style.border = v.clone();
    }
    if let Some(v) = configuration.get("start_index")
        && let Ok(n) = v.parse::<usize>()
    {
        style.start_index = n;
    }
    if let Some(v) = configuration.get("activity_format") {
        style.activity_format = v.clone();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowTarget {
    Tab(u32),
    Pane(PaneId, u32),
}

// ========== PLUGIN STATE ==========

#[derive(Clone, Default)]
pub struct State {
    pub tabs: Vec<TabInfo>,
    pub active_tab_idx: usize,
    pub mode_info: ModeInfo,
    pub pane_manifest: PaneManifest,
    pub style: StyleConfig,
    pub last_rows: usize,
    pub permissions_granted: bool,
    pub is_selectable: bool,
    pub pending_events: Vec<Event>,
    pub row_targets: Vec<Option<RowTarget>>,
    pub activity: BTreeMap<String, activity::Activity>,
    pub own_session: String,
}

#[derive(Clone, Default)]
pub struct SharedSlotState {
    pub style: StyleConfig,
    pub is_selectable: bool,
}

#[derive(Clone, Default)]
pub struct SlotFrameState {
    pub row_targets: Vec<Option<RowTarget>>,
    pub last_rows: usize,
}

#[derive(Default)]
pub struct SharedState {
    pub clients: BTreeMap<ClientId, State>,
    pub slots: BTreeMap<SlotId, SharedSlotState>,
    pub slot_frames: BTreeMap<(SlotId, ClientId), SlotFrameState>,
    pub permissions_granted: bool,
    pub permissions_requested: bool,
    pub pending_events: Vec<(Event, EventContext)>,
    pub client_seed: State,
}

#[cfg(target_arch = "wasm32")]
fn request_permissions_host() {
    request_permission(&[
        PermissionType::ReadApplicationState,
        PermissionType::ChangeApplicationState,
    ]);
}

#[cfg(not(target_arch = "wasm32"))]
fn request_permissions_host() {}

#[cfg(target_arch = "wasm32")]
fn set_selectable_slot_host(slot_id: SlotId, selectable: bool) -> Result<(), String> {
    set_selectable_slot(slot_id, selectable)
}

#[cfg(not(target_arch = "wasm32"))]
fn set_selectable_slot_host(_slot_id: SlotId, _selectable: bool) -> Result<(), String> {
    Ok(())
}

impl SharedState {
    fn target_clients(&self, context: &EventContext) -> Vec<ClientId> {
        match context.client_id {
            Some(client_id) => vec![client_id],
            None => self.clients.keys().copied().collect(),
        }
    }

    fn render_request(&self, context: &EventContext, should_render: bool) -> RenderResponse {
        if !should_render {
            RenderResponse::Nothing
        } else if let Some(client_id) = context.client_id {
            RenderResponse::Client(client_id)
        } else {
            RenderResponse::Slots(self.slots.keys().copied().collect())
        }
    }

    fn process_mouse(&mut self, mouse: Mouse, context: EventContext) -> RenderResponse {
        let Some(client_id) = context.client_id else {
            return RenderResponse::Nothing;
        };
        let Some(slot_id) = context.slot_id else {
            return RenderResponse::Nothing;
        };
        let Some(state) = self.clients.get_mut(&client_id) else {
            return RenderResponse::Nothing;
        };
        if let Some(frame) = self.slot_frames.get(&(slot_id, client_id)) {
            state.row_targets = frame.row_targets.clone();
            state.last_rows = frame.last_rows;
        }
        state.update(Event::Mouse(mouse));
        RenderResponse::Nothing
    }

    fn process_event(&mut self, event: Event, context: EventContext) -> RenderResponse {
        if let Event::Mouse(mouse) = event {
            return self.process_mouse(mouse, context);
        }
        if context.client_id.is_none() {
            self.client_seed.update(event.clone());
        }

        let mut should_render = false;
        for client_id in self.target_clients(&context) {
            if let Some(state) = self.clients.get_mut(&client_id) {
                should_render |= state.update(event.clone());
            }
        }
        self.render_request(&context, should_render)
    }

    fn permissions_were_granted(&mut self) -> RenderResponse {
        self.permissions_granted = true;
        self.client_seed.permissions_granted = true;
        let seed_pending_events = std::mem::take(&mut self.client_seed.pending_events);
        for event in seed_pending_events {
            self.client_seed.update(event);
        }
        for state in self.clients.values_mut() {
            state.permissions_granted = true;
        }
        for (slot_id, slot) in &self.slots {
            if !slot.is_selectable {
                let _ = set_selectable_slot_host(*slot_id, false);
            }
        }

        let pending_events = std::mem::take(&mut self.pending_events);
        let mut render = RenderResponse::Nothing;
        for (event, context) in pending_events {
            render = render.merge(self.process_event(event, context));
        }
        render
    }

    fn set_slot_selectable(&mut self, slot_id: SlotId, selectable: bool) {
        if let Some(slot) = self.slots.get_mut(&slot_id) {
            slot.is_selectable = selectable;
            let _ = set_selectable_slot_host(slot_id, selectable);
        }
    }

    fn set_selectable_from_pipe(&mut self, context: EventContext, selectable: bool) {
        if let Some(slot_id) = context.slot_id {
            self.set_slot_selectable(slot_id, selectable);
            return;
        }
        let slot_ids: Vec<SlotId> = self.slots.keys().copied().collect();
        for slot_id in slot_ids {
            self.set_slot_selectable(slot_id, selectable);
        }
    }

    fn toggle_selectable_from_pipe(&mut self, context: EventContext) {
        if let Some(slot_id) = context.slot_id {
            let selectable = self
                .slots
                .get(&slot_id)
                .map(|slot| !slot.is_selectable)
                .unwrap_or(false);
            self.set_slot_selectable(slot_id, selectable);
            return;
        }
        let selectable = self
            .slots
            .values()
            .next()
            .map(|slot| !slot.is_selectable)
            .unwrap_or(false);
        let slot_ids: Vec<SlotId> = self.slots.keys().copied().collect();
        for slot_id in slot_ids {
            self.set_slot_selectable(slot_id, selectable);
        }
    }
}

impl ZellijSharedPlugin for SharedState {
    fn load(&mut self, _configuration: BTreeMap<String, String>) {
        subscribe(&[
            EventType::TabUpdate,
            EventType::PaneUpdate,
            EventType::ModeUpdate,
            EventType::Mouse,
            EventType::PermissionRequestResult,
            EventType::SessionUpdate,
        ]);
    }

    fn slot_added(&mut self, slot: Slot) {
        let mut style = StyleConfig::default();
        apply_style_configuration(&mut style, &slot.configuration);
        if slot.kind == SlotKind::Pane && !self.permissions_requested {
            self.permissions_requested = true;
            request_permissions_host();
        }
        self.slots.insert(
            slot.id,
            SharedSlotState {
                style,
                is_selectable: false,
            },
        );
    }

    fn slot_removed(&mut self, slot_id: SlotId) {
        self.slots.remove(&slot_id);
        self.slot_frames.retain(|(slot, _), _| *slot != slot_id);
    }

    fn client_connected(&mut self, client_id: ClientId) {
        let mut seed = self
            .clients
            .values()
            .next()
            .cloned()
            .unwrap_or_else(|| self.client_seed.clone());
        seed.permissions_granted = self.permissions_granted;
        self.clients.entry(client_id).or_insert(seed);
    }

    fn client_disconnected(&mut self, client_id: ClientId) {
        if let Some(state) = self.clients.remove(&client_id) {
            self.client_seed = state;
        }
        self.slot_frames
            .retain(|(_, client), _| *client != client_id);
    }

    fn update(&mut self, event: Event, context: EventContext) -> RenderResponse {
        if let Event::PermissionRequestResult(status) = event {
            if status == PermissionStatus::Granted {
                return self.permissions_were_granted();
            }
            return RenderResponse::Nothing;
        }

        if !self.permissions_granted {
            self.pending_events.push((event, context));
            return RenderResponse::Nothing;
        }

        self.process_event(event, context)
    }

    fn pipe(&mut self, pipe_message: PipeMessage, context: EventContext) -> RenderResponse {
        match pipe_message.name.as_str() {
            "set_selectable" => {
                match pipe_message.payload.as_deref() {
                    Some("true") => self.set_selectable_from_pipe(context, true),
                    Some("false") => self.set_selectable_from_pipe(context, false),
                    _ => {}
                }
                RenderResponse::Nothing
            }
            "toggle_selectable" => {
                self.toggle_selectable_from_pipe(context);
                RenderResponse::Nothing
            }
            "activity" => {
                let Some(payload) = pipe_message.payload.as_deref() else {
                    return RenderResponse::Nothing;
                };
                let Some((zsession, name, pane_id, activity)) = activity::parse_activity(payload)
                else {
                    return RenderResponse::Nothing;
                };
                let key = match pane_id {
                    Some(pid) => activity_key_by_pane_id(&zsession, pid),
                    None => activity_key_by_name(&zsession, &name),
                };
                self.client_seed
                    .activity
                    .insert(key.clone(), activity.clone());
                for state in self.clients.values_mut() {
                    state.activity.insert(key.clone(), activity.clone());
                }
                RenderResponse::All
            }
            _ => RenderResponse::Nothing,
        }
    }

    fn render(&mut self, rows: usize, cols: usize, slot_id: SlotId, client_id: ClientId) {
        if !self.permissions_granted {
            return;
        }
        let Some(slot) = self.slots.get(&slot_id).cloned() else {
            return;
        };
        let Some(state) = self.clients.get_mut(&client_id) else {
            return;
        };
        state.style = slot.style.clone();
        state.permissions_granted = true;
        if state.tabs.is_empty() {
            self.slot_frames.remove(&(slot_id, client_id));
            return;
        }
        state.render_vertical(rows, cols);
        let frame = SlotFrameState {
            row_targets: std::mem::take(&mut state.row_targets),
            last_rows: rows,
        };
        self.slot_frames.insert((slot_id, client_id), frame);
    }
}

impl State {
    pub fn load(&mut self, configuration: BTreeMap<String, String>) {
        apply_style_configuration(&mut self.style, &configuration);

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

    pub fn update(&mut self, event: Event) -> bool {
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

    pub fn pipe(&mut self, pipe_message: PipeMessage) -> bool {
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

    pub fn render(&mut self, rows: usize, cols: usize) {
        self.last_rows = rows;

        if !self.permissions_granted || self.tabs.is_empty() {
            return;
        }

        self.render_vertical(rows, cols);
    }
}

impl State {
    pub fn get_focused_pane_title(&self, tab_position: usize) -> Option<String> {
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
    pub fn get_focused_pane_id(&self, tab_position: usize) -> Option<u32> {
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
    pub fn activity_keys_for_tab(&self, tab: &TabInfo) -> (Option<String>, String) {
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

    pub fn expand_overflow_format(&self, format: &str, count: usize) -> String {
        format.replace("{count}", &count.to_string())
    }

    /// Expand a tmux-style format string with tab info, returning styled text
    pub fn expand_tmux_format(&self, format: &str, tab: &TabInfo, index: usize) -> StyledText {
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
    pub fn build_line(&self, content: &StyledText, cols: usize, is_selected: bool) -> String {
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
    pub fn build_empty_line(&self, cols: usize) -> String {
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
    pub fn prune_stale_activity(&mut self) {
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

    pub fn active_tab_panes(&self) -> Vec<PaneInfo> {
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

    pub fn expand_pane_format(&self, format: &str, pane: &PaneInfo, index: usize) -> StyledText {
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

    /// Compute the full frame: one line per row plus the click target
    /// each line maps to (kept in lockstep so clicks stay aligned).
    pub fn build_frame(
        &mut self,
        rows: usize,
        cols: usize,
    ) -> (Vec<String>, Vec<Option<RowTarget>>) {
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

        (lines, targets)
    }

    pub fn render_vertical(&mut self, rows: usize, cols: usize) {
        let (lines, targets) = self.build_frame(rows, cols);
        self.row_targets = targets;

        for (i, line) in lines.iter().enumerate() {
            if i < lines.len() - 1 {
                println!("{}\x1b[m", line);
            } else {
                print!("{}\x1b[m", line);
            }
        }
    }

    pub fn get_tab_at_row(&self, row: usize) -> Option<usize> {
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

pub fn calculate_visible_range(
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

pub fn norm_session_name(s: &str) -> String {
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
pub fn activity_key_by_pane_id(zsession: &str, pane_id: u32) -> String {
    format!("{}\u{1}pid:{}", zsession, pane_id)
}

/// Activity map key for a payload identified by name (title/tab-name match).
pub fn activity_key_by_name(zsession: &str, name: &str) -> String {
    format!("{}\u{1}{}", zsession, norm_session_name(name))
}

pub fn truncate_string(s: &str, max_width: usize) -> String {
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

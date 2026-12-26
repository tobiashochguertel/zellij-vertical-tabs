use super::*;

// ---------- color specs ----------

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

// ---------- style directives ----------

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

// ---------- tmux format tokens ----------

#[test]
fn tmux_format_parses_mixed_tokens() {
    let tokens = parse_tmux_format("pre #[fg=red]{name} post {=4:index}");
    assert!(matches!(tokens[0], FormatToken::Literal(ref t) if t == "pre "));
    assert!(matches!(tokens[1], FormatToken::Style(_)));
    assert!(matches!(tokens[2], FormatToken::Variable { ref name, width: None } if name == "name"));
    assert!(matches!(tokens[3], FormatToken::Literal(ref t) if t == " post "));
    assert!(
        matches!(tokens[4], FormatToken::Variable { ref name, width: Some(4) } if name == "index")
    );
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

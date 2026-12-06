use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

pub fn render_markdown(raw: &str) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let mut in_code_block = false;
    let mut in_frontmatter = false;
    let mut checked_frontmatter_start = false;

    for (idx, raw_line) in raw.replace("\r\n", "\n").lines().enumerate() {
        let trimmed = raw_line.trim();

        if idx == 0 && trimmed == "---" {
            checked_frontmatter_start = true;
            in_frontmatter = true;
            lines.push(Line::from(Span::styled(
                "--- metadata ---",
                Style::default().fg(Color::DarkGray),
            )));
            continue;
        }
        if !checked_frontmatter_start {
            checked_frontmatter_start = true;
        }

        if in_frontmatter {
            if trimmed == "---" || trimmed == "..." {
                in_frontmatter = false;
                lines.push(Line::from(Span::styled(
                    "----------------",
                    Style::default().fg(Color::DarkGray),
                )));
                continue;
            }
            if let Some((k, v)) = raw_line.split_once(':') {
                lines.push(Line::from(vec![
                    Span::styled(
                        format!("{k}:"),
                        Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(v.to_string(), Style::default().fg(Color::Yellow)),
                ]));
            } else {
                lines.push(Line::from(Span::styled(
                    raw_line.to_string(),
                    Style::default().fg(Color::Yellow),
                )));
            }
            continue;
        }

        if trimmed.starts_with("```") {
            in_code_block = !in_code_block;
            lines.push(Line::from(Span::styled(
                raw_line.to_string(),
                Style::default().fg(Color::DarkGray),
            )));
            continue;
        }

        if in_code_block {
            lines.push(Line::from(Span::styled(
                format!("  {raw_line}"),
                Style::default().fg(Color::LightGreen),
            )));
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("# ") {
            lines.push(Line::from(Span::styled(
                rest.to_string(),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            )));
        } else if let Some(rest) = trimmed.strip_prefix("## ") {
            lines.push(Line::from(Span::styled(
                rest.to_string(),
                Style::default()
                    .fg(Color::LightBlue)
                    .add_modifier(Modifier::BOLD),
            )));
        } else if let Some(rest) = trimmed.strip_prefix("### ") {
            lines.push(Line::from(Span::styled(
                rest.to_string(),
                Style::default()
                    .fg(Color::Magenta)
                    .add_modifier(Modifier::BOLD),
            )));
        } else if let Some(rest) = trimmed.strip_prefix("> ") {
            lines.push(Line::from(vec![
                Span::styled("┃ ", Style::default().fg(Color::Cyan)),
                Span::styled(
                    rest.to_string(),
                    Style::default().fg(Color::Gray).add_modifier(Modifier::ITALIC),
                ),
            ]));
        } else if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            let indent_len = raw_line.len() - raw_line.trim_start().len();
            let indent = " ".repeat(indent_len);
            let mut spans = vec![Span::styled(
                format!("{indent}• "),
                Style::default().fg(Color::Cyan),
            )];
            spans.extend(parse_inline_spans(rest));
            lines.push(Line::from(spans));
        } else {
            lines.push(Line::from(parse_inline_spans(raw_line)));
        }
    }

    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "(empty SKILL.md)",
            Style::default().fg(Color::DarkGray),
        )));
    }

    lines
}

fn parse_inline_spans(text: &str) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    let mut rest = text;

    while let Some(start) = rest.find('`') {
        if start > 0 {
            spans.push(Span::styled(
                rest[..start].to_string(),
                Style::default().fg(Color::White),
            ));
        }
        let after = &rest[start + 1..];
        if let Some(end) = after.find('`') {
            spans.push(Span::styled(
                after[..end].to_string(),
                Style::default().fg(Color::Yellow),
            ));
            rest = &after[end + 1..];
        } else {
            spans.push(Span::styled(
                rest[start..].to_string(),
                Style::default().fg(Color::White),
            ));
            return spans;
        }
    }

    if !rest.is_empty() {
        spans.push(Span::styled(
            rest.to_string(),
            Style::default().fg(Color::White),
        ));
    }

    spans
}

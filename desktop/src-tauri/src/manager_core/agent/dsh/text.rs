//! Shared line-level text helpers for the dsh editors.
//!
//! No YAML dependency: the editors only ever splice whole line ranges, so
//! untouched bytes are preserved exactly.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DshEditError {
    rule: &'static str,
}

impl DshEditError {
    pub const fn new(rule: &'static str) -> Self {
        Self { rule }
    }

    pub fn rule(self) -> &'static str {
        self.rule
    }
}

impl std::fmt::Display for DshEditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.rule)
    }
}

impl std::error::Error for DshEditError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Line {
    pub text: String,
    pub ending: String,
}

impl Line {
    pub fn new(text: impl Into<String>, ending: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ending: ending.into(),
        }
    }

    /// Indentation in spaces, `None` for a blank line.
    pub fn indent(&self) -> Result<Option<usize>, DshEditError> {
        let mut indent = 0;
        for ch in self.text.chars() {
            match ch {
                ' ' => indent += 1,
                '\t' => return Err(DshEditError::new("tab_indentation")),
                _ => return Ok(Some(indent)),
            }
        }
        Ok(None)
    }

    pub fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }

    pub fn is_comment(&self) -> bool {
        self.text.trim_start().starts_with('#')
    }

    pub fn content(&self) -> &str {
        self.text.trim_start()
    }
}

pub fn split_lines(document: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut rest = document;
    while !rest.is_empty() {
        match rest.find('\n') {
            Some(index) => {
                let (text, tail) = rest.split_at(index);
                let ending = if text.ends_with('\r') {
                    "\r\n".to_owned()
                } else {
                    "\n".to_owned()
                };
                let text = text.strip_suffix('\r').unwrap_or(text);
                lines.push(Line::new(text, ending));
                rest = &tail[1..];
            }
            None => {
                lines.push(Line::new(rest, ""));
                rest = "";
            }
        }
    }
    lines
}

pub fn join_lines(lines: &[Line]) -> String {
    let mut out = String::new();
    for line in lines {
        out.push_str(&line.text);
        out.push_str(&line.ending);
    }
    out
}

pub fn default_ending(lines: &[Line]) -> String {
    lines
        .iter()
        .find(|line| !line.ending.is_empty())
        .map(|line| line.ending.clone())
        .unwrap_or_else(|| "\n".to_owned())
}

pub fn ensure_trailing_newline(lines: &mut Vec<Line>, ending: &str) {
    if lines.is_empty() {
        return;
    }
    if let Some(last) = lines.last_mut() {
        if last.ending.is_empty() {
            last.ending = ending.to_owned();
        }
    }
}

pub fn reject_tabs(lines: &[Line]) -> Result<(), DshEditError> {
    for line in lines {
        if line.text.trim_start_matches(' ').starts_with('\t')
            || line
                .text
                .chars()
                .take_while(|ch| *ch == ' ' || *ch == '\t')
                .any(|ch| ch == '\t')
        {
            return Err(DshEditError::new("tab_indentation"));
        }
    }
    Ok(())
}

/// `key: value` on one line. Keys must be plain; anything else is refused.
pub fn parse_key(content: &str) -> Result<(&str, &str), DshEditError> {
    let Some(colon) = content.find(':') else {
        return Err(DshEditError::new("unparseable_key_line"));
    };
    let key = &content[..colon];
    if key.is_empty()
        || !key
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.'))
    {
        return Err(DshEditError::new("unparseable_key_line"));
    }
    let rest = &content[colon + 1..];
    if !rest.is_empty() && !rest.starts_with(' ') {
        return Err(DshEditError::new("unparseable_key_line"));
    }
    Ok((key, rest.trim()))
}

/// A single-line scalar value; block scalars, anchors, tags, flow values, and
/// trailing comments are refused.
pub fn parse_scalar(value: &str) -> Result<String, DshEditError> {
    if value.is_empty() {
        return Err(DshEditError::new("unsupported_value_shape"));
    }
    if value.contains(" #") {
        return Err(DshEditError::new("unsupported_value_shape"));
    }
    let bytes = value.as_bytes();
    if bytes[0] == b'"' {
        if bytes.len() < 2 || bytes[bytes.len() - 1] != b'"' {
            return Err(DshEditError::new("unsupported_value_shape"));
        }
        let inner = &value[1..value.len() - 1];
        if inner.contains('"') && !inner.contains("\\\"") {
            return Err(DshEditError::new("unsupported_value_shape"));
        }
        return Ok(inner.replace("\\\"", "\"").replace("\\\\", "\\"));
    }
    if bytes[0] == b'\'' {
        if bytes.len() < 2 || bytes[bytes.len() - 1] != b'\'' {
            return Err(DshEditError::new("unsupported_value_shape"));
        }
        let inner = &value[1..value.len() - 1];
        if inner.contains('\'') {
            return Err(DshEditError::new("unsupported_value_shape"));
        }
        return Ok(inner.replace("''", "'"));
    }
    if matches!(
        bytes[0],
        b'|' | b'>' | b'&' | b'*' | b'!' | b'[' | b'{' | b'?' | b'@' | b'`' | b'%' | b'-'
    ) {
        return Err(DshEditError::new("unsupported_value_shape"));
    }
    if value.contains(": ") || value.ends_with(':') {
        return Err(DshEditError::new("unsupported_value_shape"));
    }
    Ok(value.to_owned())
}

/// Double-quoted YAML scalar; callers must reject control characters first.
pub fn quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

pub fn reject_js_expressions(lines: &[Line]) -> Result<(), DshEditError> {
    for line in lines {
        if line.text.contains("!!js") || line.text.contains("__jsExpr") {
            return Err(DshEditError::new("js_expression_in_managed_region"));
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyLine {
    pub name: String,
    pub line: usize,
    pub raw_value: String,
}

/// Children of the block that starts at `start`, bounded by `end` (exclusive).
///
/// Returns the child indent (`None` for an empty block), the child key lines in
/// document order, and the index of the last content line of the block.
pub fn block_keys(
    lines: &[Line],
    start: usize,
    end: usize,
    parent_indent: usize,
) -> Result<(Option<usize>, Vec<KeyLine>, usize), DshEditError> {
    let mut child_indent: Option<usize> = None;
    let mut keys: Vec<KeyLine> = Vec::new();
    let mut last = start;
    for index in start + 1..end {
        let line = &lines[index];
        if line.is_blank() || line.is_comment() {
            continue;
        }
        let Some(indent) = line.indent()? else {
            continue;
        };
        if indent <= parent_indent {
            break;
        }
        let child = match child_indent {
            None => {
                child_indent = Some(indent);
                indent
            }
            Some(known) => {
                if indent < known {
                    return Err(DshEditError::new("ambiguous_indentation"));
                }
                known
            }
        };
        if indent == child {
            let (name, raw_value) = parse_key(line.content())?;
            if keys.iter().any(|key| key.name == name) {
                return Err(DshEditError::new("duplicate_key"));
            }
            keys.push(KeyLine {
                name: name.to_owned(),
                line: index,
                raw_value: raw_value.to_owned(),
            });
        }
        last = index;
    }
    Ok((child_indent, keys, last))
}

/// Last line of the value block owned by `key_line`, bounded by `limit`.
pub fn key_block_end(lines: &[Line], key_line: usize, limit: usize, key_indent: usize) -> usize {
    let mut last = key_line;
    for index in key_line + 1..limit {
        let line = &lines[index];
        if line.is_blank() || line.is_comment() {
            continue;
        }
        let Some(indent) = line.indent().ok().flatten() else {
            continue;
        };
        if indent <= key_indent {
            break;
        }
        last = index;
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_and_joins_preserving_endings() {
        let document = "a\r\nb\nc";
        let lines = split_lines(document);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].text, "a");
        assert_eq!(lines[0].ending, "\r\n");
        assert_eq!(lines[1].ending, "\n");
        assert_eq!(lines[2].ending, "");
        assert_eq!(join_lines(&lines), document);
        assert_eq!(default_ending(&lines), "\r\n");
        assert_eq!(join_lines(&split_lines("")), "");
    }

    #[test]
    fn indent_rejects_tabs_and_reports_blank() {
        assert_eq!(Line::new("  x", "\n").indent().unwrap(), Some(2));
        assert_eq!(Line::new("   ", "\n").indent().unwrap(), None);
        assert_eq!(
            Line::new("\tx", "\n").indent().unwrap_err().rule(),
            "tab_indentation"
        );
        assert_eq!(
            reject_tabs(&[Line::new(" \tx", "\n")]).unwrap_err().rule(),
            "tab_indentation"
        );
        assert!(reject_tabs(&[Line::new("  x", "\n")]).is_ok());
    }

    #[test]
    fn parses_plain_keys_only() {
        assert_eq!(parse_key("id: llm-pi-ai").unwrap(), ("id", "llm-pi-ai"));
        assert_eq!(parse_key("a.b-c_d:").unwrap(), ("a.b-c_d", ""));
        assert!(parse_key("no-colon").is_err());
        assert!(parse_key("\"id\": x").is_err());
        assert!(parse_key(": x").is_err());
        assert!(parse_key("id:x").is_err());
    }

    #[test]
    fn parses_only_single_line_scalars() {
        assert_eq!(parse_scalar("llm-pi-ai").unwrap(), "llm-pi-ai");
        assert_eq!(parse_scalar("\"a b\"").unwrap(), "a b");
        assert_eq!(parse_scalar("'a b'").unwrap(), "a b");
        for bad in [
            "", "|", ">-", "&anchor", "*alias", "!!js x", "[1]", "{a: 1}", "a # c", "a: b",
        ] {
            assert!(parse_scalar(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn quote_escapes_backslashes_and_quotes() {
        assert_eq!(quote("plain"), "\"plain\"");
        assert_eq!(quote("a\"b"), "\"a\\\"b\"");
        assert_eq!(quote("a\\b"), "\"a\\\\b\"");
    }

    #[test]
    fn rejects_js_expressions() {
        assert!(reject_js_expressions(&[Line::new("x: 1", "\n")]).is_ok());
        assert!(reject_js_expressions(&[Line::new("x: !!js \"1\"", "\n")]).is_err());
        assert!(reject_js_expressions(&[Line::new("__jsExpr: y", "\n")]).is_err());
    }
}

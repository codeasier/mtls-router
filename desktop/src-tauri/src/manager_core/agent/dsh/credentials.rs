//! Text-block editor for the harness-level dsh credentials document
//! (`$DSH_HOME/.credentials.yaml`).
//!
//! Only the managed reference under `refs:` is ever added, replaced, or
//! removed. `version`, `records`, other refs, unknown top-level keys, comments
//! and formatting are preserved byte for byte.

use super::constants::valid_credential_ref;
use super::text::{
    block_keys, default_ending, ensure_trailing_newline, join_lines, key_block_end, parse_key,
    parse_scalar, quote, reject_tabs, split_lines, DshEditError, KeyLine, Line,
};

const VERSION_KEY: &str = "version";
const REFS_KEY: &str = "refs";

fn root_keys(lines: &[Line]) -> Result<Vec<KeyLine>, DshEditError> {
    reject_tabs(lines)?;
    let mut keys: Vec<KeyLine> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if line.is_blank() || line.is_comment() {
            continue;
        }
        let Some(indent) = line.indent()? else {
            continue;
        };
        if indent != 0 {
            continue;
        }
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
    Ok(keys)
}

fn require_version(keys: &[KeyLine]) -> Result<(), DshEditError> {
    let Some(version) = keys.iter().find(|key| key.name == VERSION_KEY) else {
        return Err(DshEditError::new("credentials_version"));
    };
    if parse_scalar(&version.raw_value)? != "1" {
        return Err(DshEditError::new("credentials_version"));
    }
    Ok(())
}

fn require_ref_name(name: &str) -> Result<(), DshEditError> {
    if valid_credential_ref(name) {
        Ok(())
    } else {
        Err(DshEditError::new("invalid_credential_ref"))
    }
}

fn require_value(value: &str) -> Result<(), DshEditError> {
    if value.is_empty() || value.chars().any(char::is_control) {
        return Err(DshEditError::new("invalid_credential_value"));
    }
    Ok(())
}

pub fn upsert_ref(document: &str, name: &str, value: &str) -> Result<String, DshEditError> {
    require_ref_name(name)?;
    require_value(value)?;
    let mut lines = split_lines(document);
    let ending = default_ending(&lines);
    let keys = root_keys(&lines)?;
    if lines.is_empty() {
        lines.push(Line::new("version: 1", ending.clone()));
        lines.push(Line::new("refs:", ending.clone()));
        lines.push(Line::new(format!("  {name}: {}", quote(value)), ending));
        return Ok(join_lines(&lines));
    }
    require_version(&keys)?;
    let Some(refs) = keys.iter().find(|key| key.name == REFS_KEY) else {
        ensure_trailing_newline(&mut lines, &ending);
        lines.push(Line::new("refs:", ending.clone()));
        lines.push(Line::new(format!("  {name}: {}", quote(value)), ending));
        return Ok(join_lines(&lines));
    };
    if !refs.raw_value.is_empty() {
        return Err(DshEditError::new("unsupported_value_shape"));
    }
    let (refs_indent, ref_keys, refs_last) = block_keys(&lines, refs.line, lines.len(), 0)?;
    let refs_indent = refs_indent.unwrap_or(2);
    let existing = ref_keys.iter().find(|key| key.name == name);
    match existing {
        Some(entry) => {
            let next_key = ref_keys
                .iter()
                .find(|key| key.line > entry.line)
                .map(|key| key.line)
                .unwrap_or(lines.len());
            let end = key_block_end(&lines, entry.line, next_key, refs_indent);
            if end != entry.line {
                return Err(DshEditError::new("unsupported_value_shape"));
            }
            lines.splice(
                entry.line..=end,
                vec![Line::new(
                    format!("{}{name}: {}", " ".repeat(refs_indent), quote(value)),
                    ending,
                )],
            );
        }
        None => {
            let insert_at = refs_last + 1;
            lines.splice(
                insert_at..insert_at,
                vec![Line::new(
                    format!("{}{name}: {}", " ".repeat(refs_indent), quote(value)),
                    ending,
                )],
            );
        }
    }
    Ok(join_lines(&lines))
}

pub fn remove_ref(document: &str, name: &str) -> Result<String, DshEditError> {
    require_ref_name(name)?;
    let mut lines = split_lines(document);
    let keys = root_keys(&lines)?;
    if lines.is_empty() {
        return Ok(join_lines(&lines));
    }
    require_version(&keys)?;
    let Some(refs) = keys.iter().find(|key| key.name == REFS_KEY) else {
        return Ok(join_lines(&lines));
    };
    if !refs.raw_value.is_empty() {
        return Err(DshEditError::new("unsupported_value_shape"));
    }
    let (refs_indent, ref_keys, _) = block_keys(&lines, refs.line, lines.len(), 0)?;
    let Some(refs_indent) = refs_indent else {
        return Ok(join_lines(&lines));
    };
    let Some(entry) = ref_keys.iter().find(|key| key.name == name) else {
        return Ok(join_lines(&lines));
    };
    let next_key = ref_keys
        .iter()
        .find(|key| key.line > entry.line)
        .map(|key| key.line)
        .unwrap_or(lines.len());
    let end = key_block_end(&lines, entry.line, next_key, refs_indent);
    if end != entry.line {
        return Err(DshEditError::new("unsupported_value_shape"));
    }
    lines.splice(entry.line..=end, std::iter::empty());
    Ok(join_lines(&lines))
}

pub fn has_ref(document: &str, name: &str) -> Result<bool, DshEditError> {
    require_ref_name(name)?;
    let lines = split_lines(document);
    let keys = root_keys(&lines)?;
    if lines.is_empty() {
        return Ok(false);
    }
    require_version(&keys)?;
    let Some(refs) = keys.iter().find(|key| key.name == REFS_KEY) else {
        return Ok(false);
    };
    if !refs.raw_value.is_empty() {
        return Err(DshEditError::new("unsupported_value_shape"));
    }
    let (_, ref_keys, _) = block_keys(&lines, refs.line, lines.len(), 0)?;
    Ok(ref_keys.iter().any(|key| key.name == name))
}

/// Reference names declared under `refs:`.
pub fn ref_names(document: &str) -> Result<Vec<String>, DshEditError> {
    let lines = split_lines(document);
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    let keys = root_keys(&lines)?;
    require_version(&keys)?;
    let Some(refs) = keys.iter().find(|key| key.name == REFS_KEY) else {
        return Ok(Vec::new());
    };
    if !refs.raw_value.is_empty() {
        return Err(DshEditError::new("unsupported_value_shape"));
    }
    let (_, ref_keys, _) = block_keys(&lines, refs.line, lines.len(), 0)?;
    Ok(ref_keys.into_iter().map(|key| key.name).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "version: 1\nrefs:\n  OTHER_KEY: other-value\nrecords:\n  scope/id:\n    tag: value\n# trailing comment\nunknown: kept\n";

    #[test]
    fn creates_document_when_empty() {
        let out = upsert_ref("", "CODEASIER_ROUTER_KEY", "secret").expect("upsert");
        assert_eq!(
            out,
            "version: 1\nrefs:\n  CODEASIER_ROUTER_KEY: \"secret\"\n"
        );
    }

    #[test]
    fn adds_ref_preserving_everything_else() {
        let out = upsert_ref(DOC, "CODEASIER_ROUTER_KEY", "secret").expect("upsert");
        assert!(out.contains("  OTHER_KEY: other-value\n"));
        assert!(out.contains("  CODEASIER_ROUTER_KEY: \"secret\"\n"));
        assert!(out.contains("records:\n  scope/id:\n    tag: value\n"));
        assert!(out.ends_with("# trailing comment\nunknown: kept\n"));
    }

    #[test]
    fn adds_refs_section_when_missing() {
        let out =
            upsert_ref("version: 1\nrecords:\n  a/b:\n    tag: v\n", "KEY", "v").expect("upsert");
        assert!(out.contains("records:\n  a/b:\n    tag: v\nrefs:\n  KEY: \"v\"\n"));
    }

    #[test]
    fn replaces_and_is_idempotent() {
        let first = upsert_ref(DOC, "KEY", "one").expect("upsert");
        let second = upsert_ref(&first, "KEY", "one").expect("upsert");
        assert_eq!(first, second);
        let third = upsert_ref(&first, "KEY", "two").expect("upsert");
        assert!(third.contains("  KEY: \"two\"\n"));
        assert!(!third.contains("\"one\""));
        assert_eq!(third.matches("\n  KEY:").count(), 1);
    }

    #[test]
    fn removes_only_the_managed_ref() {
        let with_ref = upsert_ref(DOC, "KEY", "secret").expect("upsert");
        let cleaned = remove_ref(&with_ref, "KEY").expect("remove");
        assert!(!cleaned.contains("\n  KEY:"));
        assert!(cleaned.contains("  OTHER_KEY: other-value\n"));
        assert!(cleaned.ends_with("# trailing comment\nunknown: kept\n"));
        assert_eq!(remove_ref(&cleaned, "KEY").expect("remove"), cleaned);
    }

    #[test]
    fn refuses_unsafe_documents() {
        let cases: &[(&str, &str, &str)] = &[
            ("missing version", "refs:\n  A: b\n", "credentials_version"),
            (
                "wrong version",
                "version: 2\nrefs:\n",
                "credentials_version",
            ),
            (
                "inline refs",
                "version: 1\nrefs: {}\n",
                "unsupported_value_shape",
            ),
            (
                "duplicate root key",
                "version: 1\nrefs:\nrefs:\n",
                "duplicate_key",
            ),
            (
                "tab indentation",
                "version: 1\nrefs:\n\tA: b\n",
                "tab_indentation",
            ),
            (
                "multi-line ref value",
                "version: 1\nrefs:\n  KEY:\n    nested: 1\n",
                "unsupported_value_shape",
            ),
        ];
        for (name, document, rule) in cases {
            let error = upsert_ref(document, "KEY", "secret").expect_err(name);
            assert_eq!(error.rule(), *rule, "{name}");
        }
    }

    #[test]
    fn rejects_invalid_names_and_values() {
        assert_eq!(
            upsert_ref(DOC, "1BAD", "v").unwrap_err().rule(),
            "invalid_credential_ref"
        );
        assert_eq!(
            upsert_ref(DOC, "KEY", "").unwrap_err().rule(),
            "invalid_credential_value"
        );
        assert_eq!(
            upsert_ref(DOC, "KEY", "a\nb").unwrap_err().rule(),
            "invalid_credential_value"
        );
    }

    #[test]
    fn has_ref_reports_presence() {
        assert!(has_ref(DOC, "OTHER_KEY").expect("has"));
        assert!(!has_ref(DOC, "KEY").expect("has"));
        assert!(!has_ref("", "KEY").expect("has"));
        assert!(has_ref("version: 1\n", "KEY").expect("has") == false);
    }

    #[test]
    fn preserves_crlf() {
        let out = upsert_ref("version: 1\r\nrefs:\r\n  A: b\r\n", "KEY", "v").expect("upsert");
        assert!(out.contains("\r\n  KEY: \"v\"\r\n"));
        assert!(out.contains("\r\n  A: b\r\n"));
    }
}

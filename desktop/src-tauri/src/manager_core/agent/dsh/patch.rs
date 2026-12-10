//! Text-block editor for a dsh profile patch (`cordis.patch.yml`).
//!
//! The document is a top-level YAML sequence of patch entries. This editor
//! only ever locates the `llm-pi-ai` entry and the managed route block inside
//! `config.providers`, then splices whole line ranges. Every other byte is
//! preserved, and anything it cannot prove is refused.

use super::config::{DshModel, DshRoute};
use super::constants::{ENTRY_ID, ENTRY_NAME};
use super::text::{
    block_keys, default_ending, ensure_trailing_newline, join_lines, key_block_end, parse_key,
    parse_scalar, quote, reject_js_expressions, reject_tabs, split_lines, DshEditError, KeyLine,
    Line,
};

#[derive(Clone, Debug)]
struct Row {
    start: usize,
    end: usize,
    key_indent: usize,
    keys: Vec<KeyLine>,
}

impl Row {
    fn key(&self, name: &str) -> Option<&KeyLine> {
        self.keys.iter().find(|key| key.name == name)
    }
}

fn rows(lines: &[Line]) -> Result<Vec<Row>, DshEditError> {
    reject_tabs(lines)?;
    let mut starts: Vec<usize> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if line.is_blank() || line.is_comment() {
            continue;
        }
        let Some(indent) = line.indent()? else {
            continue;
        };
        let content = line.content();
        if indent == 0 {
            if !(content == "-" || content.starts_with("- ")) {
                return Err(DshEditError::new("root_not_sequence"));
            }
            starts.push(index);
        } else if starts.is_empty() {
            return Err(DshEditError::new("root_not_sequence"));
        }
    }
    let mut parsed = Vec::with_capacity(starts.len());
    for (position, start) in starts.iter().copied().enumerate() {
        let end = starts.get(position + 1).copied().unwrap_or(lines.len());
        parsed.push(parse_row(lines, start, end)?);
    }
    Ok(parsed)
}

fn parse_row(lines: &[Line], start: usize, end: usize) -> Result<Row, DshEditError> {
    let dash = lines[start].content();
    let after = &dash[1..];
    let leading = after.len() - after.trim_start().len();
    let dash_has_key = !after.trim().is_empty();
    let key_indent = if dash_has_key {
        1 + leading
    } else {
        let mut found = None;
        for line in &lines[start + 1..end] {
            if line.is_blank() || line.is_comment() {
                continue;
            }
            let Some(indent) = line.indent()? else {
                continue;
            };
            if indent == 0 {
                return Err(DshEditError::new("malformed_row"));
            }
            found = Some(indent);
            break;
        }
        found.ok_or(DshEditError::new("malformed_row"))?
    };
    let mut keys: Vec<KeyLine> = Vec::new();
    if dash_has_key {
        let (name, raw_value) = parse_key(after.trim_start())?;
        keys.push(KeyLine {
            name: name.to_owned(),
            line: start,
            raw_value: raw_value.to_owned(),
        });
    }
    for index in start + 1..end {
        let line = &lines[index];
        if line.is_blank() || line.is_comment() {
            continue;
        }
        let Some(indent) = line.indent()? else {
            continue;
        };
        if indent < key_indent {
            return Err(DshEditError::new("malformed_row"));
        }
        if indent == key_indent {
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
    }
    if keys.is_empty() {
        return Err(DshEditError::new("malformed_row"));
    }
    Ok(Row {
        start,
        end,
        key_indent,
        keys,
    })
}

/// The row's `id`, or `None` when the row provably cannot be our entry.
///
/// An id shape this editor cannot parse is tolerated only when nothing in the
/// row could resolve to the managed entry id: no occurrence of the entry id and
/// no `!!js` / `__jsExpr` expression that could compute it.
fn row_id(row: &Row, lines: &[Line]) -> Result<Option<String>, DshEditError> {
    let Some(id) = row.key("id") else {
        return Ok(None);
    };
    match parse_scalar(&id.raw_value) {
        Ok(value) => Ok(Some(value)),
        Err(_) => {
            let span = &lines[row.start..row.end.min(lines.len())];
            let suspicious = span.iter().any(|line| {
                line.text.contains(ENTRY_ID)
                    || line.text.contains("!!js")
                    || line.text.contains("__jsExpr")
            });
            if suspicious {
                Err(DshEditError::new("unsupported_value_shape"))
            } else {
                Ok(None)
            }
        }
    }
}

fn target_row<'a>(rows: &'a [Row], lines: &[Line]) -> Result<Option<&'a Row>, DshEditError> {
    let mut candidates: Vec<&Row> = Vec::new();
    for row in rows {
        let Some(id) = row_id(row, lines)? else {
            continue;
        };
        if id != ENTRY_ID {
            continue;
        }
        if row.key("insert").is_some() {
            return Err(DshEditError::new("entry_has_insert"));
        }
        if let Some(name) = row.key("name") {
            if parse_scalar(&name.raw_value)? != ENTRY_NAME {
                return Err(DshEditError::new("entry_name_mismatch"));
            }
        }
        candidates.push(row);
    }
    match candidates.len() {
        0 => Ok(None),
        1 => Ok(Some(candidates[0])),
        _ => Err(DshEditError::new("multiple_entries")),
    }
}

fn render_route(
    route: &DshRoute,
    api_key_env: &str,
    base_url: &str,
    indent: usize,
    ending: &str,
) -> Vec<Line> {
    let mut models = route.models.clone();
    models.sort_by(|left, right| left.id.cmp(&right.id));
    let pad = " ".repeat(indent);
    let mut out = vec![
        Line::new(format!("{pad}{}:", route.route_key), ending),
        Line::new(format!("{pad}  apiKeyEnv: {}", quote(api_key_env)), ending),
        Line::new(format!("{pad}  api: {}", quote(&route.api)), ending),
        Line::new(format!("{pad}  baseURL: {}", quote(base_url)), ending),
        Line::new(format!("{pad}  models:"), ending),
    ];
    for model in &models {
        out.extend(render_model(model, indent + 4, ending));
    }
    out
}

fn render_model(model: &DshModel, indent: usize, ending: &str) -> Vec<Line> {
    let pad = " ".repeat(indent);
    let inner = " ".repeat(indent + 2);
    let mut out = vec![Line::new(
        format!("{pad}- id: {}", quote(&model.id)),
        ending,
    )];
    if let Some(name) = &model.name {
        out.push(Line::new(format!("{inner}name: {}", quote(name)), ending));
    }
    out.push(Line::new(
        format!("{inner}contextWindow: {}", model.context_window),
        ending,
    ));
    out.push(Line::new(
        format!("{inner}maxTokens: {}", model.max_tokens),
        ending,
    ));
    out.push(Line::new(format!("{inner}input:"), ending));
    let mut modalities = model.input.clone();
    modalities.sort();
    for modality in &modalities {
        out.push(Line::new(
            format!("{}  - {}", " ".repeat(indent + 2), quote(modality)),
            ending,
        ));
    }
    out
}

fn require_block_key(key: &KeyLine) -> Result<(), DshEditError> {
    if key.raw_value.is_empty() {
        Ok(())
    } else {
        Err(DshEditError::new("unsupported_value_shape"))
    }
}

fn entry_region(lines: &[Line], row: &Row) -> Result<(), DshEditError> {
    reject_js_expressions(&lines[row.start..row.end.min(lines.len())])
}

fn upsert_into_row(
    lines: &mut Vec<Line>,
    row: &Row,
    managed: &DshRoute,
    api_key_env: &str,
    base_url: &str,
    ending: &str,
) -> Result<(), DshEditError> {
    entry_region(lines, row)?;
    let route_key = managed.route_key.as_str();
    let Some(config_key) = row.key("config") else {
        let pad = " ".repeat(row.key_indent);
        let mut block = vec![
            Line::new(format!("{pad}config:"), ending),
            Line::new(format!("{pad}  providers:"), ending),
        ];
        block.extend(render_route(
            managed,
            api_key_env,
            base_url,
            row.key_indent + 4,
            ending,
        ));
        let insert_at = row.end;
        lines.splice(insert_at..insert_at, block);
        return Ok(());
    };
    require_block_key(config_key)?;
    let (config_indent, config_keys, config_last) =
        block_keys(lines, config_key.line, row.end, row.key_indent)?;
    let config_indent = config_indent.unwrap_or(row.key_indent + 2);
    let Some(providers_key) = config_keys.iter().find(|key| key.name == "providers") else {
        let pad = " ".repeat(config_indent);
        let mut block = vec![Line::new(format!("{pad}providers:"), ending)];
        block.extend(render_route(
            managed,
            api_key_env,
            base_url,
            config_indent + 2,
            ending,
        ));
        let insert_at = config_last + 1;
        lines.splice(insert_at..insert_at, block);
        return Ok(());
    };
    require_block_key(providers_key)?;
    let (providers_indent, route_keys, providers_last) =
        block_keys(lines, providers_key.line, row.end, config_indent)?;
    let providers_indent = providers_indent.unwrap_or(config_indent + 2);
    let existing = route_keys.iter().find(|key| key.name == route_key);
    match existing {
        Some(route) => {
            let next_key = route_keys
                .iter()
                .find(|key| key.line > route.line)
                .map(|key| key.line)
                .unwrap_or(row.end);
            let end = key_block_end(lines, route.line, next_key, providers_indent);
            reject_js_expressions(&lines[route.line..=end])?;
            let block = render_route(managed, api_key_env, base_url, providers_indent, ending);
            lines.splice(route.line..=end, block);
        }
        None => {
            let block = render_route(managed, api_key_env, base_url, providers_indent, ending);
            let insert_at = providers_last + 1;
            lines.splice(insert_at..insert_at, block);
        }
    }
    Ok(())
}

pub fn upsert_route(
    document: &str,
    managed: &DshRoute,
    api_key_env: &str,
    base_url: &str,
) -> Result<String, DshEditError> {
    let mut lines = split_lines(document);
    let ending = default_ending(&lines);
    let parsed = rows(&lines)?;
    match target_row(&parsed, &lines)? {
        None => {
            let mut block = vec![
                Line::new(format!("- id: {ENTRY_ID}"), ending.clone()),
                Line::new("  config:", ending.clone()),
                Line::new("    providers:", ending.clone()),
            ];
            block.extend(render_route(managed, api_key_env, base_url, 6, &ending));
            ensure_trailing_newline(&mut lines, &ending);
            lines.extend(block);
        }
        Some(row) => {
            let row = row.clone();
            upsert_into_row(&mut lines, &row, managed, api_key_env, base_url, &ending)?;
        }
    }
    Ok(join_lines(&lines))
}

pub fn remove_route(document: &str, route_key: &str) -> Result<String, DshEditError> {
    let mut lines = split_lines(document);
    let parsed = rows(&lines)?;
    let Some(row) = target_row(&parsed, &lines)? else {
        return Ok(join_lines(&lines));
    };
    let row = row.clone();
    entry_region(&lines, &row)?;
    let Some(config_key) = row.key("config") else {
        return Ok(join_lines(&lines));
    };
    require_block_key(config_key)?;
    let (config_indent, config_keys, _) =
        block_keys(&lines, config_key.line, row.end, row.key_indent)?;
    let Some(config_indent) = config_indent else {
        return Ok(join_lines(&lines));
    };
    let Some(providers_key) = config_keys.iter().find(|key| key.name == "providers") else {
        return Ok(join_lines(&lines));
    };
    require_block_key(providers_key)?;
    let (providers_indent, route_keys, _) =
        block_keys(&lines, providers_key.line, row.end, config_indent)?;
    let Some(providers_indent) = providers_indent else {
        return Ok(join_lines(&lines));
    };
    let Some(route) = route_keys.iter().find(|key| key.name == route_key) else {
        return Ok(join_lines(&lines));
    };
    let next_key = route_keys
        .iter()
        .find(|key| key.line > route.line)
        .map(|key| key.line)
        .unwrap_or(row.end);
    let end = key_block_end(&lines, route.line, next_key, providers_indent);
    reject_js_expressions(&lines[route.line..=end])?;
    lines.splice(route.line..=end, std::iter::empty());
    Ok(join_lines(&lines))
}

pub fn has_route(document: &str, route_key: &str) -> Result<bool, DshEditError> {
    let lines = split_lines(document);
    let parsed = rows(&lines)?;
    let Some(row) = target_row(&parsed, &lines)? else {
        return Ok(false);
    };
    let Some(config_key) = row.key("config") else {
        return Ok(false);
    };
    require_block_key(config_key)?;
    let (config_indent, config_keys, _) =
        block_keys(&lines, config_key.line, row.end, row.key_indent)?;
    let Some(config_indent) = config_indent else {
        return Ok(false);
    };
    let Some(providers_key) = config_keys.iter().find(|key| key.name == "providers") else {
        return Ok(false);
    };
    require_block_key(providers_key)?;
    let (_, route_keys, _) = block_keys(&lines, providers_key.line, row.end, config_indent)?;
    Ok(route_keys.iter().any(|key| key.name == route_key))
}

/// Route keys declared under the managed entry's `config.providers`.
///
/// Detection uses this to tell "a pi-ai route exists" from "the patch document
/// exists"; it never proves the route is the one this manager wrote.
pub fn route_keys(document: &str) -> Result<Vec<String>, DshEditError> {
    let lines = split_lines(document);
    let parsed = rows(&lines)?;
    let Some(row) = target_row(&parsed, &lines)? else {
        return Ok(Vec::new());
    };
    let Some(config_key) = row.key("config") else {
        return Ok(Vec::new());
    };
    require_block_key(config_key)?;
    let (config_indent, config_keys, _) =
        block_keys(&lines, config_key.line, row.end, row.key_indent)?;
    let Some(config_indent) = config_indent else {
        return Ok(Vec::new());
    };
    let Some(providers_key) = config_keys.iter().find(|key| key.name == "providers") else {
        return Ok(Vec::new());
    };
    require_block_key(providers_key)?;
    let (_, routes, _) = block_keys(&lines, providers_key.line, row.end, config_indent)?;
    Ok(routes.into_iter().map(|key| key.name).collect())
}

/// Whether a patch document defines `llm-pi-ai` configuration. Used for the
/// home patch: dsh itself refuses profile edits when the home patch overrides
/// the same entry.
pub fn entry_overrides(document: &str) -> Result<bool, DshEditError> {
    let lines = split_lines(document);
    let parsed = rows(&lines)?;
    for row in &parsed {
        let Some(id) = row_id(row, &lines)? else {
            continue;
        };
        if id == ENTRY_ID && row.key("config").is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn validate_document(document: &str) -> Result<(), DshEditError> {
    let lines = split_lines(document);
    let parsed = rows(&lines)?;
    target_row(&parsed, &lines)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const REF: &str = "CODEASIER_ROUTER_KEY";

    fn config() -> DshRoute {
        DshRoute {
            route_key: "codeasier-router".to_owned(),
            api: "openai-responses".to_owned(),
            models: vec![DshModel {
                id: "alias/model".to_owned(),
                name: Some("Model".to_owned()),
                context_window: 200_000,
                max_tokens: 8_192,
                input: vec!["text".to_owned(), "image".to_owned()],
            }],
        }
    }

    const BASE: &str = "# leading comment\n- id: ui-chat\n  name: '@deepseek-ai/dsh-client-ui-chat'\n  config:\n    theme: dark\n\n- id: llm-pi-ai\n  config:\n    providers:\n      other-route:\n        apiKeyEnv: OTHER\n        api: openai-completions\n        baseURL: https://example.test/v1\n        models:\n          - id: m\n            contextWindow: 1\n            maxTokens: 2\n            input:\n              - text\n# trailing comment\n";

    #[test]
    fn writes_one_block_per_route_and_migrates_legacy_keys() {
        let chat = DshRoute {
            route_key: "cRouterChat".to_owned(),
            api: "openai-completions".to_owned(),
            models: vec![DshModel {
                id: "model-a".to_owned(),
                name: None,
                context_window: 1,
                max_tokens: 2,
                input: vec!["text".to_owned()],
            }],
        };
        let gemini = DshRoute {
            route_key: "cRouterGemini".to_owned(),
            api: "google-generative-ai".to_owned(),
            models: vec![DshModel {
                id: "model-b".to_owned(),
                name: None,
                context_window: 3,
                max_tokens: 4,
                input: vec!["text".to_owned()],
            }],
        };
        let legacy = "    providers:\n      codeasier-router:\n        api: openai-responses\n";
        let base = format!(
            "- id: llm-pi-ai\n  config:\n{legacy}      other-route:\n        api: openai-completions\n"
        );
        let mut document =
            upsert_route(&base, &chat, REF, "http://127.0.0.1:19099/v1").expect("chat route");
        document = upsert_route(&document, &gemini, REF, "http://127.0.0.1:19099/v1beta")
            .expect("gemini route");
        document = remove_route(&document, "codeasier-router").expect("migrate legacy");
        assert!(document.contains("cRouterChat:"));
        assert!(document.contains("cRouterGemini:"));
        assert!(document.contains("baseURL: \"http://127.0.0.1:19099/v1beta\""));
        assert!(!document.contains("codeasier-router"));
        // Foreign routes are untouched.
        assert!(document.contains("other-route:"));
    }

    #[test]
    fn appends_entry_to_empty_document() {
        let out = upsert_route("", &config(), REF, "http://127.0.0.1:19099/v1").expect("upsert");
        assert_eq!(
            out,
            "- id: llm-pi-ai\n  config:\n    providers:\n      codeasier-router:\n        apiKeyEnv: \"CODEASIER_ROUTER_KEY\"\n        api: \"openai-responses\"\n        baseURL: \"http://127.0.0.1:19099/v1\"\n        models:\n          - id: \"alias/model\"\n            name: \"Model\"\n            contextWindow: 200000\n            maxTokens: 8192\n            input:\n              - \"image\"\n              - \"text\"\n"
        );
    }

    #[test]
    fn appends_route_and_preserves_everything_else() {
        let out = upsert_route(BASE, &config(), REF, "http://127.0.0.1:19099/v1").expect("upsert");
        assert!(out.starts_with("# leading comment\n- id: ui-chat\n"));
        assert!(out.contains("      other-route:\n        apiKeyEnv: OTHER\n"));
        assert!(out.contains("      codeasier-router:\n"));
        assert!(out.ends_with("# trailing comment\n"));
        assert!(!out.contains("!!js"));
    }

    #[test]
    fn is_idempotent() {
        let once = upsert_route(BASE, &config(), REF, "http://127.0.0.1:19099/v1").expect("upsert");
        let twice =
            upsert_route(&once, &config(), REF, "http://127.0.0.1:19099/v1").expect("upsert");
        assert_eq!(once, twice);
    }

    #[test]
    fn replaces_existing_route_block_only() {
        let first =
            upsert_route(BASE, &config(), REF, "http://127.0.0.1:19099/v1").expect("upsert");
        let mut changed = config();
        changed.models[0].max_tokens = 4_096;
        let second =
            upsert_route(&first, &changed, REF, "http://127.0.0.1:19099/v1").expect("upsert");
        assert!(second.contains("maxTokens: 4096"));
        assert!(!second.contains("maxTokens: 8192"));
        assert!(second.contains("      other-route:\n"));
        assert_eq!(second.matches("codeasier-router:").count(), 1);
    }

    #[test]
    fn removes_only_the_managed_route() {
        let with_route =
            upsert_route(BASE, &config(), REF, "http://127.0.0.1:19099/v1").expect("upsert");
        let cleaned = remove_route(&with_route, "codeasier-router").expect("remove");
        assert!(!cleaned.contains("codeasier-router"));
        assert!(cleaned.contains("      other-route:\n"));
        assert!(cleaned.starts_with("# leading comment\n- id: ui-chat\n"));
        assert!(cleaned.ends_with("# trailing comment\n"));
        assert_eq!(
            remove_route(&cleaned, "codeasier-router").expect("remove"),
            cleaned
        );
    }

    #[test]
    fn adds_config_section_when_entry_has_none() {
        let document = "- id: llm-pi-ai\n";
        let out =
            upsert_route(document, &config(), REF, "http://127.0.0.1:19099/v1").expect("upsert");
        assert!(out.starts_with("- id: llm-pi-ai\n  config:\n    providers:\n"));
        assert!(has_route(&out, "codeasier-router").expect("has"));
    }

    #[test]
    fn adds_providers_section_when_config_has_none() {
        let document = "- id: llm-pi-ai\n  config:\n    other: 1\n";
        let out =
            upsert_route(document, &config(), REF, "http://127.0.0.1:19099/v1").expect("upsert");
        assert!(out.contains("    other: 1\n    providers:\n"));
        assert!(has_route(&out, "codeasier-router").expect("has"));
    }

    #[test]
    fn refuses_unsafe_documents() {
        let cases: &[(&str, &str, &str)] = &[
            ("root mapping", "id: llm-pi-ai\n", "root_not_sequence"),
            (
                "two entries",
                "- id: llm-pi-ai\n  config:\n    providers: {}\n- id: llm-pi-ai\n  config:\n    providers: {}\n",
                "multiple_entries",
            ),
            (
                "name mismatch",
                "- id: llm-pi-ai\n  name: '@other/plugin'\n  config:\n    providers:\n",
                "entry_name_mismatch",
            ),
            (
                "insert row",
                "- id: llm-pi-ai\n  insert: []\n",
                "entry_has_insert",
            ),
            (
                "tab indentation",
                "- id: llm-pi-ai\n  config:\n\tproviders:\n",
                "tab_indentation",
            ),
            (
                "js expression in entry",
                "- id: llm-pi-ai\n  config:\n    providers:\n      r:\n        api: !!js \"x\"\n",
                "js_expression_in_managed_region",
            ),
            (
                "inline config value",
                "- id: llm-pi-ai\n  config: {}\n",
                "unsupported_value_shape",
            ),
            (
                "duplicate key in entry",
                "- id: llm-pi-ai\n  config:\n    providers:\n    providers:\n",
                "duplicate_key",
            ),
            (
                "ambiguous indentation",
                "- id: llm-pi-ai\n  config:\n      providers:\n    other: 1\n",
                "ambiguous_indentation",
            ),
            (
                "unparseable key line",
                "- id: llm-pi-ai\n  config:\n    \"providers\":\n",
                "unparseable_key_line",
            ),
            ("empty row", "-\n", "malformed_row"),
        ];
        for (name, document, rule) in cases {
            let error = upsert_route(document, &config(), REF, "http://127.0.0.1:19099/v1")
                .expect_err(name);
            assert_eq!(error.rule(), *rule, "{name}");
        }
    }

    #[test]
    fn preserves_crlf_and_unicode() {
        let document = "- id: llm-pi-ai\r\n  config:\r\n    providers:\r\n      other: \"值\"\r\n";
        let out =
            upsert_route(document, &config(), REF, "http://127.0.0.1:19099/v1").expect("upsert");
        assert!(out.contains("\r\n      other: \"值\"\r\n"));
        assert!(out.contains("\r\n      codeasier-router:\r\n"));
        assert!(!out.contains("\n      codeasier-router:\n"));
    }

    #[test]
    fn entry_overrides_detects_home_patch_config() {
        assert!(entry_overrides("- id: llm-pi-ai\n  config:\n    providers: {}\n").expect("ok"));
        assert!(!entry_overrides("- id: llm-pi-ai\n").expect("ok"));
        assert!(!entry_overrides("- id: orca-agent-hooks\n  config: {}\n").expect("ok"));
        assert!(entry_overrides("id: x\n").is_err());
    }

    #[test]
    fn has_route_and_validate_report_structure() {
        assert!(!has_route(BASE, "codeasier-router").expect("has"));
        assert!(has_route(BASE, "other-route").expect("has"));
        assert!(validate_document(BASE).is_ok());
        assert!(validate_document("id: x\n").is_err());
    }
}

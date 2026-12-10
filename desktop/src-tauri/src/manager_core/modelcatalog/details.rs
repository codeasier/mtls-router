use std::collections::btree_map::Entry;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::error::CatalogError;
use super::parse::{parse, valid_id, MAX_MODELS};

pub const MAX_DETAIL_STRING_BYTES: usize = 128;
pub const MAX_DETAIL_LIST: usize = 32;
pub const MAX_DETAIL_TOKENS: u64 = 1 << 40;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct ThinkingRange {
    pub min: u64,
    pub max: u64,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct ModelDetails {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_output: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_length: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_completion_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vision: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pdf: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_input: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_input: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_output: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_output: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_can_disable: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_range: Option<ThinkingRange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_levels: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocols: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recommended_protocol: Option<String>,
}

impl ModelDetails {
    pub fn is_empty(&self) -> bool {
        self.context_window.is_none()
            && self.max_output.is_none()
            && self.context_length.is_none()
            && self.max_completion_tokens.is_none()
            && self.vision.is_none()
            && self.pdf.is_none()
            && self.audio_input.is_none()
            && self.video_input.is_none()
            && self.image_output.is_none()
            && self.audio_output.is_none()
            && self.search.is_none()
            && self.tools.is_none()
            && self.reasoning.is_none()
            && self.thinking_format.is_none()
            && self.thinking_can_disable.is_none()
            && self.thinking_range.is_none()
            && self.thinking_levels.is_none()
            && self.protocols.is_none()
            && self.recommended_protocol.is_none()
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Catalog {
    pub models: Vec<String>,
    pub details: Vec<ModelDetails>,
}

pub fn parse_catalog(body: &[u8], simplify: bool) -> Result<Catalog, CatalogError> {
    let models = parse(body, simplify)?;
    Ok(Catalog {
        models,
        details: parse_details(body, simplify),
    })
}

pub fn parse_details(body: &[u8], simplify: bool) -> Vec<ModelDetails> {
    let Ok(root) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };
    let Some(items) = root.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut collected: BTreeMap<String, Option<ModelDetails>> = BTreeMap::new();
    for item in items.iter().take(MAX_MODELS) {
        let Some(object) = item.as_object() else {
            continue;
        };
        let Some(id) = object.get("id").and_then(Value::as_str) else {
            continue;
        };
        if !valid_id(id) || (simplify && id.contains('/')) {
            continue;
        }
        let parsed = details_for(id, object);
        match collected.entry(id.to_owned()) {
            Entry::Vacant(slot) => {
                slot.insert(parsed);
            }
            Entry::Occupied(mut slot) => {
                slot.insert(None);
            }
        }
    }
    collected.into_values().flatten().collect()
}

fn details_for(id: &str, item: &Map<String, Value>) -> Option<ModelDetails> {
    if let Some(kind) = item.get("kind") {
        if kind.as_str() != Some("llm") {
            return None;
        }
    }
    let capabilities = item.get("capabilities")?.as_object()?;
    let mut details = ModelDetails {
        id: id.to_owned(),
        ..ModelDetails::default()
    };
    details.context_window = optional_tokens(capabilities.get("contextWindow")).ok()?;
    details.max_output = optional_tokens(capabilities.get("maxOutput")).ok()?;
    details.vision = optional_bool(capabilities.get("vision")).ok()?;
    details.pdf = optional_bool(capabilities.get("pdf")).ok()?;
    details.audio_input = optional_bool(capabilities.get("audioInput")).ok()?;
    details.video_input = optional_bool(capabilities.get("videoInput")).ok()?;
    details.image_output = optional_bool(capabilities.get("imageOutput")).ok()?;
    details.audio_output = optional_bool(capabilities.get("audioOutput")).ok()?;
    details.search = optional_bool(capabilities.get("search")).ok()?;
    details.tools = optional_bool(capabilities.get("tools")).ok()?;
    details.reasoning = optional_bool(capabilities.get("reasoning")).ok()?;
    details.thinking_format = optional_text(capabilities.get("thinkingFormat")).ok()?;
    details.thinking_can_disable = optional_bool(capabilities.get("thinkingCanDisable")).ok()?;
    details.thinking_range = optional_range(capabilities.get("thinkingRange")).ok()?;
    details.thinking_levels = optional_list(capabilities.get("thinkingLevels")).ok()?;
    details.context_length = optional_tokens(item.get("context_length")).ok()?;
    details.max_completion_tokens = optional_tokens(item.get("max_completion_tokens")).ok()?;
    details.protocols = optional_list(item.get("protocols")).ok()?;
    details.recommended_protocol = match (
        details.protocols.as_ref(),
        optional_text(item.get("recommended_protocol")).ok()?,
    ) {
        (Some(protocols), Some(recommended)) if protocols.contains(&recommended) => {
            Some(recommended)
        }
        _ => None,
    };
    if details.is_empty() {
        return None;
    }
    Some(details)
}

fn optional_bool(value: Option<&Value>) -> Result<Option<bool>, ()> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(flag)) => Ok(Some(*flag)),
        Some(_) => Err(()),
    }
}

fn optional_tokens(value: Option<&Value>) -> Result<Option<u64>, ()> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) => {
            let Some(tokens) = number.as_u64() else {
                return Err(());
            };
            if tokens == 0 || tokens > MAX_DETAIL_TOKENS {
                return Err(());
            }
            Ok(Some(tokens))
        }
        Some(_) => Err(()),
    }
}

fn optional_bound(value: Option<&Value>) -> Result<u64, ()> {
    match value {
        Some(Value::Number(number)) => {
            let Some(bound) = number.as_u64() else {
                return Err(());
            };
            if bound > MAX_DETAIL_TOKENS {
                return Err(());
            }
            Ok(bound)
        }
        _ => Err(()),
    }
}

fn optional_text(value: Option<&Value>) -> Result<Option<String>, ()> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => {
            if text.is_empty()
                || text.len() > MAX_DETAIL_STRING_BYTES
                || text.chars().any(char::is_control)
            {
                return Err(());
            }
            Ok(Some(text.clone()))
        }
        Some(_) => Err(()),
    }
}

fn optional_list(value: Option<&Value>) -> Result<Option<Vec<String>>, ()> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(items)) => {
            if items.len() > MAX_DETAIL_LIST {
                return Err(());
            }
            let mut collected = Vec::with_capacity(items.len());
            for item in items {
                collected.push(optional_text(Some(item))?.ok_or(())?);
            }
            Ok(Some(collected))
        }
        Some(_) => Err(()),
    }
}

fn optional_range(value: Option<&Value>) -> Result<Option<ThinkingRange>, ()> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(map)) => {
            let min = optional_bound(map.get("min"))?;
            let max = optional_bound(map.get("max"))?;
            if min > max {
                return Err(());
            }
            Ok(Some(ThinkingRange { min, max }))
        }
        Some(_) => Err(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn details_of(body: &str, id: &str) -> Option<ModelDetails> {
        parse_details(body.as_bytes(), false)
            .into_iter()
            .find(|details| details.id == id)
    }

    #[test]
    fn parses_complete_capabilities() {
        let body = r#"{"data":[{"id":"m","capabilities":{
            "vision":true,"pdf":false,"audioInput":true,"videoInput":false,
            "imageOutput":false,"audioOutput":false,"search":true,"tools":true,
            "reasoning":true,"thinkingFormat":"claude-adaptive","thinkingCanDisable":false,
            "thinkingRange":{"min":0,"max":24576},"thinkingLevels":["low","high"],
            "contextWindow":1000000,"maxOutput":128000},
            "context_length":1000000,"max_completion_tokens":128000,
            "protocols":["openai-chat","anthropic-messages"],
            "recommended_protocol":"anthropic-messages"}]}"#;
        let details = details_of(body, "m").expect("details");
        assert_eq!(details.context_window, Some(1_000_000));
        assert_eq!(details.max_output, Some(128_000));
        assert_eq!(details.context_length, Some(1_000_000));
        assert_eq!(details.max_completion_tokens, Some(128_000));
        assert_eq!(details.vision, Some(true));
        assert_eq!(details.pdf, Some(false));
        assert_eq!(details.audio_input, Some(true));
        assert_eq!(details.video_input, Some(false));
        assert_eq!(details.search, Some(true));
        assert_eq!(details.tools, Some(true));
        assert_eq!(details.reasoning, Some(true));
        assert_eq!(details.thinking_format.as_deref(), Some("claude-adaptive"));
        assert_eq!(details.thinking_can_disable, Some(false));
        assert_eq!(
            details.thinking_range,
            Some(ThinkingRange {
                min: 0,
                max: 24_576
            })
        );
        assert_eq!(
            details.thinking_levels.as_deref(),
            Some(["low".to_owned(), "high".to_owned()].as_slice())
        );
        assert_eq!(
            details.protocols.as_deref(),
            Some(["openai-chat".to_owned(), "anthropic-messages".to_owned()].as_slice())
        );
        assert_eq!(
            details.recommended_protocol.as_deref(),
            Some("anthropic-messages")
        );
    }

    #[test]
    fn missing_capabilities_yields_no_details() {
        let body = r#"{"data":[{"id":"m","context_length":1000,"max_completion_tokens":10}]}"#;
        assert!(details_of(body, "m").is_none());
    }

    #[test]
    fn non_llm_kind_yields_no_details() {
        let body = r#"{"data":[{"id":"s","kind":"webSearch","capabilities":{"tools":true}}]}"#;
        assert!(details_of(body, "s").is_none());
        let llm = r#"{"data":[{"id":"m","kind":"llm","capabilities":{"tools":true}}]}"#;
        assert!(details_of(llm, "m").is_some());
    }

    #[test]
    fn malformed_capability_drops_only_that_entry() {
        let body = r#"{"data":[
            {"id":"bad","capabilities":{"contextWindow":"1000"}},
            {"id":"good","capabilities":{"contextWindow":1000}}
        ]}"#;
        let details = parse_details(body.as_bytes(), false);
        assert_eq!(details.len(), 1);
        assert_eq!(details[0].id, "good");
    }

    #[test]
    fn out_of_range_and_wrong_types_drop_entry() {
        let cases = [
            r#"{"data":[{"id":"m","capabilities":{"contextWindow":0}}]}"#,
            r#"{"data":[{"id":"m","capabilities":{"contextWindow":-1}}]}"#,
            r#"{"data":[{"id":"m","capabilities":{"contextWindow":1.5}}]}"#,
            r#"{"data":[{"id":"m","capabilities":{"vision":"yes"}}]}"#,
            r#"{"data":[{"id":"m","capabilities":{"thinkingRange":{"min":10,"max":1}}}]}"#,
            r#"{"data":[{"id":"m","capabilities":{"thinkingLevels":[1]}}]}"#,
            r#"{"data":[{"id":"m","capabilities":{"thinkingFormat":""}}]}"#,
            r#"{"data":[{"id":"m","capabilities":[]}]}"#,
        ];
        for body in cases {
            assert!(
                parse_details(body.as_bytes(), false).is_empty(),
                "expected drop for {body}"
            );
        }
    }

    #[test]
    fn unknown_protocol_values_are_kept_verbatim() {
        let body = r#"{"data":[{"id":"m","capabilities":{"tools":true},
            "protocols":["future-protocol"],"recommended_protocol":"future-protocol"}]}"#;
        let details = details_of(body, "m").expect("details");
        assert_eq!(
            details.protocols.as_deref(),
            Some(["future-protocol".to_owned()].as_slice())
        );
        assert_eq!(
            details.recommended_protocol.as_deref(),
            Some("future-protocol")
        );
    }

    #[test]
    fn recommended_protocol_outside_protocols_is_unknown() {
        let body = r#"{"data":[{"id":"m","capabilities":{"tools":true},
            "protocols":["openai-chat"],"recommended_protocol":"anthropic-messages"}]}"#;
        let details = details_of(body, "m").expect("details");
        assert_eq!(details.recommended_protocol, None);
        assert!(details.protocols.is_some());
    }

    #[test]
    fn recommended_protocol_without_protocols_is_unknown() {
        let body = r#"{"data":[{"id":"m","capabilities":{"tools":true},
            "recommended_protocol":"openai-chat"}]}"#;
        let details = details_of(body, "m").expect("details");
        assert_eq!(details.recommended_protocol, None);
    }

    #[test]
    fn duplicate_ids_drop_details() {
        let body = r#"{"data":[
            {"id":"m","capabilities":{"tools":true}},
            {"id":"m","capabilities":{"vision":true}}
        ]}"#;
        assert!(parse_details(body.as_bytes(), false).is_empty());
    }

    #[test]
    fn simplify_matches_model_filtering() {
        let body = r#"{"data":[
            {"id":"alias/model","capabilities":{"tools":true}},
            {"id":"plain","capabilities":{"tools":true}}
        ]}"#;
        let simplified = parse_details(body.as_bytes(), true);
        assert_eq!(simplified.len(), 1);
        assert_eq!(simplified[0].id, "plain");
        assert_eq!(parse_details(body.as_bytes(), false).len(), 2);
    }

    #[test]
    fn details_are_sorted_and_bounded() {
        let mut body = String::from("{\"data\":[");
        for index in 0..(MAX_MODELS + 10) {
            if index > 0 {
                body.push(',');
            }
            body.push_str(&format!(
                "{{\"id\":\"m{index:05}\",\"capabilities\":{{\"tools\":true}}}}"
            ));
        }
        body.push_str("]}");
        let details = parse_details(body.as_bytes(), false);
        assert_eq!(details.len(), MAX_MODELS);
        assert_eq!(details[0].id, "m00000");
    }

    #[test]
    fn invalid_bodies_yield_no_details() {
        for body in [
            "",
            "null",
            "[]",
            "{}",
            r#"{"data":null}"#,
            r#"{"data":[1,2,3]}"#,
            r#"{"data":[{"id":""}]}"#,
        ] {
            assert!(parse_details(body.as_bytes(), false).is_empty(), "{body}");
        }
    }

    #[test]
    fn parse_catalog_keeps_models_and_details() {
        let body = r#"{"data":[
            {"id":"b","capabilities":{"tools":true}},
            {"id":"a"}
        ]}"#;
        let catalog = parse_catalog(body.as_bytes(), false).expect("catalog");
        assert_eq!(catalog.models, ["a", "b"]);
        assert_eq!(catalog.details.len(), 1);
        assert_eq!(catalog.details[0].id, "b");
    }

    #[test]
    fn details_serialize_without_unknown_fields() {
        let body = r#"{"data":[{"id":"m","capabilities":{"tools":true,"contextWindow":10}}]}"#;
        let details = details_of(body, "m").expect("details");
        let value = serde_json::to_value(&details).expect("value");
        assert_eq!(value["id"], "m");
        assert_eq!(value["tools"], true);
        assert_eq!(value["context_window"], 10);
        assert!(value.get("vision").is_none());
        assert!(value.get("recommended_protocol").is_none());
    }
}

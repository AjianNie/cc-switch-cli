//! Request-side compatibility for Codex native Responses providers.

use serde_json::{json, Value};

const ORPHAN_TOOL_OUTPUT_MARKER: &str = "[tool_result without a matching tool_call]";
const MESSAGE_CONTENT_PART_TYPES: &[&str] = &["input_text", "input_image", "input_file"];

/// Convert Codex-generated function output receipts without a usable call ID
/// into user messages, preserving their contents for strict Responses APIs.
/// Outputs with IDs remain untouched because they may pair with a call stored
/// behind `previous_response_id`.
pub(crate) fn normalize_call_id_less_tool_outputs(body: &mut Value) -> bool {
    let Some(input) = body.get_mut("input").and_then(Value::as_array_mut) else {
        return false;
    };

    let mut changed = false;
    for item in input {
        if item.get("type").and_then(Value::as_str) != Some("function_call_output") {
            continue;
        }
        let has_call_id = item
            .get("call_id")
            .and_then(Value::as_str)
            .is_some_and(|call_id| !call_id.trim().is_empty());
        if has_call_id {
            continue;
        }

        let content = match item.get("output") {
            Some(Value::String(text)) if !text.is_empty() => {
                vec![input_text_part(&format!(
                    "{ORPHAN_TOOL_OUTPUT_MARKER}\n{text}"
                ))]
            }
            Some(Value::Array(parts)) => {
                let mut content = vec![input_text_part(ORPHAN_TOOL_OUTPUT_MARKER)];
                content.extend(parts.iter().map(|part| {
                    if part
                        .get("type")
                        .and_then(Value::as_str)
                        .is_some_and(|kind| MESSAGE_CONTENT_PART_TYPES.contains(&kind))
                    {
                        part.clone()
                    } else {
                        input_text_part(&part.to_string())
                    }
                }));
                content
            }
            Some(Value::Null | Value::String(_)) | None => {
                vec![input_text_part(ORPHAN_TOOL_OUTPUT_MARKER)]
            }
            Some(other) => vec![input_text_part(&format!(
                "{ORPHAN_TOOL_OUTPUT_MARKER}\n{other}"
            ))],
        };

        *item = json!({
            "type": "message",
            "role": "user",
            "content": content
        });
        changed = true;
    }
    changed
}

/// Chat-format bridges can produce reasoning entries with synthetic IDs but no
/// encrypted state that the IDs refer to. Native Responses providers reject
/// those stale references; remove only the unverifiable reasoning ID while
/// preserving summaries, content, and tool-call identifiers.
pub(crate) fn strip_unverifiable_reasoning_ids(body: &mut Value) -> usize {
    if body.get("store").and_then(Value::as_bool) == Some(true) {
        return 0;
    }
    let Some(items) = body.get_mut("input").and_then(Value::as_array_mut) else {
        return 0;
    };

    let mut stripped = 0;
    for item in items {
        if item.get("type").and_then(Value::as_str) != Some("reasoning") {
            continue;
        }
        let has_encrypted_state = item
            .get("encrypted_content")
            .and_then(Value::as_str)
            .is_some_and(|encrypted| !encrypted.is_empty());
        if has_encrypted_state {
            continue;
        }
        stripped += usize::from(
            item.as_object_mut()
                .is_some_and(|object| object.remove("id").is_some()),
        );
    }
    stripped
}

fn input_text_part(text: &str) -> Value {
    json!({ "type": "input_text", "text": text })
}

#[cfg(test)]
mod tests {
    use super::{normalize_call_id_less_tool_outputs, strip_unverifiable_reasoning_ids};
    use serde_json::json;

    #[test]
    fn normalizes_missing_and_blank_call_ids_and_keeps_paired_outputs() {
        let mut body = json!({
            "previous_response_id": "resp_previous",
            "input": [
                {"type": "function_call_output", "id": "fco_missing", "output": "receipt"},
                {"type": "function_call_output", "call_id": null, "output": "null id"},
                {"type": "function_call_output", "call_id": "", "output": "empty id"},
                {"type": "function_call_output", "call_id": "  ", "output": "blank id"},
                {"type": "function_call_output", "call_id": "call_previous", "output": "paired"}
            ]
        });

        assert!(normalize_call_id_less_tool_outputs(&mut body));
        for item in &body["input"].as_array().unwrap()[..4] {
            assert_eq!(item["type"], "message");
            assert_eq!(item["role"], "user");
            assert!(item["content"][0]["text"]
                .as_str()
                .unwrap()
                .starts_with("[tool_result without a matching tool_call]"));
        }
        assert_eq!(
            body["input"][0]["content"][0]["text"],
            "[tool_result without a matching tool_call]\nreceipt"
        );
        assert_eq!(
            body["input"][4],
            json!({"type": "function_call_output", "call_id": "call_previous", "output": "paired"})
        );
        assert_eq!(body["previous_response_id"], "resp_previous");
        let normalized = body.clone();
        assert!(!normalize_call_id_less_tool_outputs(&mut body));
        assert_eq!(body, normalized);
    }

    #[test]
    fn strips_unverifiable_reasoning_ids_but_preserves_other_state() {
        let mut body = json!({
            "store": false,
            "input": [
                {"type":"reasoning", "id":"rs_bridge", "summary":[{"type":"summary_text","text":"kept"}], "content":[{"type":"reasoning_text","text":"thought"}], "encrypted_content":null},
                {"type":"function_call", "id":"fc_1", "call_id":"call_1"},
                {"type":"function_call_output", "id":"fco_1", "call_id":"call_1"},
                {"type":"reasoning", "id":"rs_native", "encrypted_content":"gAAAA-state"}
            ]
        });
        assert_eq!(strip_unverifiable_reasoning_ids(&mut body), 1);
        assert!(body["input"][0].get("id").is_none());
        assert_eq!(body["input"][0]["summary"][0]["text"], "kept");
        assert_eq!(body["input"][0]["content"][0]["text"], "thought");
        assert_eq!(body["input"][1]["id"], "fc_1");
        assert_eq!(body["input"][2]["call_id"], "call_1");
        assert_eq!(body["input"][3]["id"], "rs_native");
        let once = body.clone();
        assert_eq!(strip_unverifiable_reasoning_ids(&mut body), 0);
        assert_eq!(body, once);
    }

    #[test]
    fn preserves_unverifiable_reasoning_ids_when_response_storage_is_enabled() {
        let mut body = json!({"store":true, "input":[{"type":"reasoning", "id":"rs_1"}]});
        let original = body.clone();
        assert_eq!(strip_unverifiable_reasoning_ids(&mut body), 0);
        assert_eq!(body, original);
    }

    #[test]
    fn preserves_text_and_image_output_parts() {
        let mut body = json!({
            "input": [{
                "type": "function_call_output",
                "output": [
                    {"type": "input_text", "text": "screenshot"},
                    {"type": "input_image", "image_url": "data:image/png;base64,AAAA"},
                    {"type": "unknown_part", "value": 1}
                ]
            }]
        });

        assert!(normalize_call_id_less_tool_outputs(&mut body));
        assert_eq!(body["input"][0]["content"].as_array().unwrap().len(), 4);
        assert_eq!(
            body["input"][0]["content"][0]["text"],
            "[tool_result without a matching tool_call]"
        );
        assert_eq!(body["input"][0]["content"][1]["text"], "screenshot");
        assert_eq!(body["input"][0]["content"][2]["type"], "input_image");
        assert_eq!(
            body["input"][0]["content"][3]["text"],
            r#"{"type":"unknown_part","value":1}"#
        );
    }

    #[test]
    fn leaves_valid_history_and_non_array_input_unchanged() {
        let mut body = json!({"input": [
            {"type": "function_call", "call_id": "call_1", "name": "shell"},
            {"type": "function_call_output", "call_id": "call_1", "output": "ok"},
            {"type": "tool_search_output", "output": "ok"}
        ]});
        let original = body.clone();
        assert!(!normalize_call_id_less_tool_outputs(&mut body));
        assert_eq!(body, original);

        let mut scalar_input = json!({"input": "hello"});
        let original = scalar_input.clone();
        assert!(!normalize_call_id_less_tool_outputs(&mut scalar_input));
        assert_eq!(scalar_input, original);
    }
}

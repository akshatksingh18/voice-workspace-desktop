//! Opt-in local cleanup of messy dictation by Spokenly Cleanup 1 (a
//! Qwen3-0.6B-Base fine-tune, Apache-2.0, by Spokenly) on a llama.cpp server
//! on this computer. Off by default and in the test profile.
//!
//! Only text the gate calls messy is sent ([`cleanup_reasons`]); the guard
//! ([`guard_cleanup`]) keeps the app's number and time style and refuses an
//! answer with words the speaker never said, and the meaning check
//! (`crate::edit_check::keeps_meaning`) one that changed a number, dropped a
//! name or added or removed a "not". Any failure, a cut-off answer or
//! a wait over 1.5 s keeps the app's own text. Nothing leaves the loopback
//! address, and no text is logged. In the lab this made 17 of 28 messy
//! synthetic clips exact (7 for the rules alone) and changed no clean text.
//!
//! `crate::local_cleanup_server` runs the server when llama.cpp and the model
//! are in `Data/local-cleanup/`; otherwise one started by hand on port 8189 is
//! used (`llama-server -m cleanup-1-q8_0.gguf --host 127.0.0.1 --port 8189`).

use crate::audio_toolkit::{cleanup_reasons, guard_cleanup};
use crate::local_cleanup_server::{endpoint, Endpoint};
use log::{debug, warn};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_millis(1500);

/// Spokenly Cleanup 1's documented prompt: `text:` then `out:`, with the text
/// before the cursor, when known, as `before:`.
fn prompt(text: &str, before: Option<&str>) -> String {
    match before {
        Some(before) => format!("before: {before}\ntext: {text}\nout:"),
        None => format!("text: {text}\nout:"),
    }
}

/// An answer that continues the text before the cursor, as its own sentence:
/// History keeps it that way, and the paste fits it to the cursor again.
fn own_sentence(answer: &str) -> String {
    let answer = answer.trim_start_matches(|c: char| c.is_whitespace() || ".,;:!?".contains(c));
    let mut letters = answer.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// The answer of a llama.cpp `/completion` reply, unless it was cut off by
/// the token limit (a cut answer would drop the end of the dictation).
fn answer_from(reply: &Value) -> Option<&str> {
    let cut = reply.get("stopped_limit").and_then(Value::as_bool) == Some(true)
        || reply.get("stop_type").and_then(Value::as_str) == Some("limit");
    let answer = reply.get("content")?.as_str()?.trim();
    (!cut && !answer.is_empty()).then_some(answer)
}

/// The cleaned text, or `None` to keep the app's text. `before` reads the text
/// before the cursor and is called only for a text the gate sends.
pub async fn clean_up(text: &str, before: impl FnOnce() -> Option<String>) -> Option<String> {
    // The prompt is one line per key; laid-out text is left as it is.
    if text.contains('\n') {
        return None;
    }
    let reasons = cleanup_reasons(text);
    if reasons.is_empty() {
        return None;
    }
    let reasons = reasons.join(", ");
    if let Some(before) = before() {
        let cleaned = ask(text, Some(&before), &reasons).await;
        // The model may copy a spelling from that text, which the guard
        // refuses; the dictation alone is then tried as usual.
        if cleaned.is_some() {
            return cleaned;
        }
    }
    ask(text, None, &reasons).await
}

/// One request and its checks.
async fn ask(text: &str, before: Option<&str>, reasons: &str) -> Option<String> {
    let started = Instant::now();
    let client = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .no_proxy()
        .build()
        .ok()?;
    let words = text.split_whitespace().count();
    let body = json!({
        "prompt": prompt(text, before),
        "temperature": 0,
        "n_predict": (words * 3).clamp(64, 1024),
    });
    let Endpoint { port, key } = endpoint();
    let mut request = client
        .post(format!("http://127.0.0.1:{port}/completion"))
        .json(&body);
    if let Some(key) = key {
        request = request.bearer_auth(key);
    }
    let reply = request
        .send()
        .await
        .and_then(|response| response.error_for_status());
    let reply: Value = match reply {
        Ok(response) => match response.json().await {
            Ok(value) => value,
            Err(error) => {
                warn!("Local cleanup reply unreadable ({error}); kept the app's text");
                return None;
            }
        },
        Err(error) => {
            warn!(
                "Local cleanup unavailable (timeout: {}, connect: {}); kept the app's text",
                error.is_timeout(),
                error.is_connect()
            );
            return None;
        }
    };
    // The guard, then the meaning check: no number, name or "not" may change,
    // except one the speaker took back or repeated.
    let guarded = answer_from(&reply)
        .map(|answer| match before {
            Some(_) => own_sentence(answer),
            None => answer.to_string(),
        })
        .filter(|answer| !answer.is_empty())
        .and_then(|answer| guard_cleanup(text, &answer))
        .filter(|cleaned| crate::edit_check::keeps_meaning(text, cleaned));
    debug!(
        "Local cleanup ({reasons}{}) in {} ms: {}",
        if before.is_some() {
            ", with the text before the cursor"
        } else {
            ""
        },
        started.elapsed().as_millis(),
        if guarded.is_some() {
            "used"
        } else {
            "refused by the guard"
        }
    );
    guarded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prompt_is_spokenly_plain_format() {
        assert_eq!(
            prompt("um so we meet at three", None),
            "text: um so we meet at three\nout:"
        );
        assert_eq!(
            prompt("um ship it today", Some("I think we should")),
            "before: I think we should\ntext: um ship it today\nout:"
        );
    }

    #[test]
    fn an_answer_that_continues_a_sentence_is_kept_as_its_own() {
        for (answer, kept) in [
            ("ship it today.", "Ship it today."),
            (
                ". are we still on for tonight?",
                "Are we still on for tonight?",
            ),
            ("$40 is fine.", "$40 is fine."),
            (".", ""),
        ] {
            assert_eq!(own_sentence(answer), kept);
        }
        // A spelling copied from the text before the cursor was never said.
        let said = "Uh, kestral needs, needs two more servers by Monday.";
        assert_eq!(
            guard_cleanup(said, "Kestrel needs two more servers by Monday."),
            None
        );
    }

    #[test]
    fn a_cut_off_or_empty_answer_is_not_used() {
        let done = json!({"content": " We meet at 3.", "stop_type": "eos", "stopped_limit": false});
        assert_eq!(answer_from(&done), Some("We meet at 3."));
        let cut = json!({"content": " We meet", "stop_type": "limit", "stopped_limit": true});
        assert_eq!(answer_from(&cut), None);
        assert_eq!(answer_from(&json!({"content": "  "})), None);
        assert_eq!(answer_from(&json!({"error": "busy"})), None);
    }

    #[test]
    fn clean_and_laid_out_text_is_never_sent() {
        let unread = || -> Option<String> { panic!("the cursor's text is not needed") };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        // Neither reaches the network, so no server is needed.
        assert_eq!(
            runtime.block_on(clean_up("The meeting is at 4 p.m.", unread)),
            None
        );
        assert_eq!(
            runtime.block_on(clean_up(
                "Hi Sam,\n\nUm, the report is attached.\n\nThanks,\nAlex",
                unread
            )),
            None
        );
    }
}

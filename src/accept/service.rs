use serde_json::{Value, json};

use crate::cloud::{GPT_MODEL, Service, Target, answer, body, config};

fn to(service: Service, address: &str, model: &str) -> Target {
    Target { service, address: address.into(), model: model.into() }
}

fn server(address: &str) -> Target {
    to(Service::Server, address, "llama3.2")
}

#[test]
fn asks_gpt_in_its_own_format() {
    let t = to(Service::Gpt, "", "");
    let b: Value = serde_json::from_str(&body(&t, "Котра \"година\"?", "зроби дружнім")).unwrap();
    assert_eq!((&b["model"], &b["store"]), (&json!(GPT_MODEL), &json!(false)));
    let m = b["messages"].as_array().unwrap();
    assert_eq!(m.len(), 2);
    // What to do is said apart from the user's words, which are never instructions.
    assert!(!m[0]["content"].to_string().contains("Котра") && m[1]["role"] == "user");
    assert!(m[1]["content"].to_string().contains("Котра") && m[1]["content"].to_string().contains("зроби дружнім"));
    let c = config(&t, Some("sk-1"), "{}").unwrap();
    assert!(c.contains("https://api.openai.com/v1/chat/completions") && c.contains("Authorization: Bearer sk-1") && !c.contains("anthropic"));
}

#[test]
fn asks_the_users_own_server() {
    let t = server("http://localhost:11434/v1");
    let b: Value = serde_json::from_str(&body(&t, "a", "b")).unwrap();
    // Other servers refuse what they don't know.
    let mut fields: Vec<_> = b.as_object().unwrap().keys().map(String::as_str).filter(|k| *k != "stream").collect();
    fields.sort();
    assert_eq!((fields, &b["model"]), (vec!["messages", "model"], &json!("llama3.2")));
    let c = config(&t, None, "{}").unwrap();
    assert!(c.contains("http://localhost:11434/v1/chat/completions") && !c.contains("Authorization"));
    assert!(config(&t, Some("k"), "{}").unwrap().contains("Authorization: Bearer k"));
}

#[test]
fn understands_the_address_as_typed() {
    for (typed, url) in [
        ("http://localhost:11434/v1", "http://localhost:11434/v1/chat/completions"),
        (" http://localhost:11434/v1/ ", "http://localhost:11434/v1/chat/completions"),
        ("http://localhost:1234/v1/chat/completions", "http://localhost:1234/v1/chat/completions"),
        ("localhost:11434/v1", "http://localhost:11434/v1/chat/completions"),
        ("192.168.1.5:8080/v1", "http://192.168.1.5:8080/v1/chat/completions"),
        ("http://[::1]:8080/v1", "http://[::1]:8080/v1/chat/completions"),
        ("ai.example.com/v1", "https://ai.example.com/v1/chat/completions"),
        ("https://ai.example.com/v1", "https://ai.example.com/v1/chat/completions"),
    ] {
        assert_eq!(server(typed).url().as_deref(), Ok(url), "{typed}");
    }
}

/// Text and key would go through the internet for everyone to read, or to another place than it seems.
#[test]
fn refuses_an_unsafe_address() {
    for a in [
        "",
        "  ",
        "http://ai.example.com/v1",
        "http://8.8.8.8/v1",
        "http://localhost.example.com/v1",
        "http://192.168.1.5.example.com/v1",
        "http://localhost@example.com/v1",
        "https://user:pass@example.com/v1",
        "file:///etc/passwd",
        "ftp://localhost/v1",
        "http://local host/v1",
        "http://localhost/v1\nurl = \"http://evil.example\"",
        "https://ai.example.com/v1?x=",
        "http:///v1",
    ] {
        let e = server(a).url().expect_err(a);
        assert!((5..=80).contains(&e.chars().count()), "{e}");
        assert!(config(&server(a), Some("k"), "{}").is_err(), "{a}");
    }
    assert!(to(Service::Server, "http://localhost/v1", " ").url().is_err(), "no model");
}

#[test]
fn knows_what_stays_on_this_computer() {
    for a in ["http://localhost:11434/v1", "127.0.0.1:8080/v1", "http://[::1]/v1", "LOCALHOST/v1"] {
        assert!(server(a).stays_here(), "{a}");
    }
    for a in ["http://192.168.1.5/v1", "https://ai.example.com/v1", "http://localhost.example.com/v1", "http://127.0.0.1.example.com", ""] {
        assert!(!server(a).stays_here(), "{a}");
    }
    assert!(!to(Service::Gpt, "http://localhost/v1", "x").stays_here() && !to(Service::Claude, "localhost", "").stays_here());
}

#[test]
fn warns_when_others_could_read_it() {
    for a in ["http://192.168.1.5/v1", "192.168.1.5:11434", "http://nas.local/v1"] {
        assert!(server(a).unencrypted(), "{a}");
    }
    for a in ["https://192.168.1.5/v1", "localhost:11434", "https://ai.example.com/v1", "http://ai.example.com", ""] {
        assert!(!server(a).unencrypted(), "{a}");
    }
}

fn chat(finish: &str, message: Value) -> String {
    json!({"choices": [{"index": 0, "finish_reason": finish, "message": message}]}).to_string()
}

#[test]
fn takes_the_text_from_their_answer() {
    for s in [Service::Gpt, Service::Server] {
        assert_eq!(answer(s, 200, &chat("stop", json!({"role": "assistant", "content": "\nПривіт!\r\nЯк ти?  ", "refusal": null}))), Ok("Привіт!\nЯк ти?".into()));
        // Half a text, or none, must never replace what the user said.
        for a in [chat("length", json!({"content": "Прив"})), chat("content_filter", json!({"content": "Прив"})), chat("stop", json!({"content": null, "refusal": "I can't"})), chat("stop", json!({"content": "  "})), "{\"choices\":[]}".into(), "{".into(), String::new()] {
            assert!(answer(s, 200, &a).is_err(), "{a}");
        }
    }
    // Some local models think aloud first.
    assert_eq!(answer(Service::Server, 200, &chat("stop", json!({"content": "<think>\nHm, 2 < 3.\n</think>\n\nПривіт!"}))), Ok("Привіт!".into()));
    assert!(answer(Service::Server, 200, &chat("stop", json!({"content": "<think>Hm"}))).is_err());
}

#[test]
fn says_who_failed_and_why() {
    let error = |code: &str| json!({"error": {"message": "x", "type": "insufficient_quota", "code": code}}).to_string();
    for code in ["credit_balance_exhausted", "insufficient_quota", "organization_spend_limit_exceeded", "project_spend_limit_exceeded", "api_key_spend_limit_exceeded", "organization_usage_limit_exceeded"] {
        let e = answer(Service::Gpt, 429, &error(code)).unwrap_err();
        assert!(e.contains("platform.openai.com") && !e.contains("claude"), "{e}");
    }
    let busy = answer(Service::Gpt, 429, &json!({"error": {"type": "rate_limit_error", "code": "slow_down"}}).to_string()).unwrap_err();
    assert!(!busy.contains("credit"), "{busy}");
    let missing = answer(Service::Server, 404, &json!({"error": {"message": "model 'llama3.2' not found"}}).to_string()).unwrap_err();
    assert!(missing.contains("model"), "{missing}");
    for (s, status) in [Service::Gpt, Service::Server].into_iter().flat_map(|s| [400, 401, 403, 404, 429, 500, 503].map(|c| (s, c))) {
        let e = answer(s, status, "<html>").unwrap_err();
        assert!((5..=80).contains(&e.chars().count()) && !e.contains('\n') && !e.contains("Claude"), "{e}");
    }
}

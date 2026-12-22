//! The conversation as the page shows it, and the lines Claude Code writes (Codex's: codex.rs).

use serde::Serialize;
use serde_json::{Value, json};

/// How many messages the Claude tab keeps.
const KEEP: usize = 100;
pub const SIGN_IN: &str = "Sign in to Claude Code first";
pub const LOST: &str = "It stopped. Send again to go on.";
const PAID: &str = "Claude Code is using a paid API key, not your subscription.";

#[derive(Clone, Serialize)]
pub struct Turn {
    pub mine: bool,
    pub text: String,
}

/// Something Claude wants to do and may not do yet.
#[derive(Clone, Serialize)]
pub struct Ask {
    pub id: String,
    pub title: String,
    /// All of it: what is allowed is exactly what was shown.
    pub detail: String,
    #[serde(skip)]
    input: Value,
}

#[derive(Clone, Serialize)]
pub struct ChatState {
    pub turns: Vec<Turn>,
    pub busy: bool,
    /// Oldest first; the page shows the first one.
    pub asks: Vec<Ask>,
    pub problem: Option<String>,
    /// There is an earlier conversation that the next message goes on with.
    pub earlier: bool,
    #[serde(skip)]
    stopping: bool,
    /// The next text starts a new paragraph.
    #[serde(skip)]
    fresh: bool,
}

#[derive(Debug, PartialEq)]
pub enum Heard {
    Nothing,
    /// More of an answer; there are many of these.
    Text,
    Changed,
    /// The id of the conversation.
    Session(String),
    Asks,
    /// A line to send back.
    Reply(Value),
    Done,
    /// The process must go: it would cost money, or do things unseen.
    Ended,
    /// The conversation to go on with no longer exists.
    Gone,
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

/// What an action is called and the whole of what it would do.
fn describe(tool: &str, input: &Value) -> (String, String) {
    let field = |k: &str| input[k].as_str().map(str::to_string);
    let whole = || serde_json::to_string_pretty(input).unwrap_or_default();
    let (title, detail) = match tool {
        "Bash" | "PowerShell" if input["run_in_background"] == true => {
            ("Run a command in the background", field("command"))
        }
        "Bash" | "PowerShell" => ("Run a command", field("command")),
        "Write" => (
            "Write a file",
            field("file_path")
                .zip(field("content"))
                .map(|(p, c)| format!("{p}\n\n{c}")),
        ),
        "Edit" => (
            "Change a file",
            field("file_path")
                .zip(field("old_string").zip(field("new_string")))
                .map(|(p, (old, new))| {
                    let every = if input["replace_all"] == true {
                        " everywhere"
                    } else {
                        ""
                    };
                    format!("{p}\n\nReplace{every}:\n{old}\n\nWith:\n{new}")
                }),
        ),
        "Read" => ("Read a file", field("file_path")),
        "Glob" | "Grep" => ("Look through files", None),
        "WebFetch" => ("Open a web page", field("url")),
        "WebSearch" => ("Search the web", field("query")),
        _ => ("", None),
    };
    let title = if title.is_empty() {
        format!("Use {tool}")
    } else {
        title.into()
    };
    (title, detail.unwrap_or_else(whole))
}

impl Ask {
    pub fn new(id: String, title: String, detail: String, input: Value) -> Self {
        Ask {
            id,
            title,
            detail,
            input,
        }
    }
}

impl ChatState {
    pub const fn new() -> Self {
        ChatState {
            turns: Vec::new(),
            busy: false,
            asks: Vec::new(),
            problem: None,
            earlier: false,
            stopping: false,
            fresh: false,
        }
    }

    fn push(&mut self, mine: bool, text: &str) {
        self.turns.push(Turn {
            mine,
            text: text.into(),
        });
        let extra = self.turns.len().saturating_sub(KEEP);
        self.turns.drain(..extra);
    }

    pub fn sent(&mut self, text: &str) {
        self.push(true, text);
        self.busy = true;
        self.stopping = false;
        self.fresh = false;
        self.problem = None;
        self.earlier = false;
    }

    /// True when Stop was pressed before and nothing came of it.
    pub fn stop(&mut self) -> bool {
        self.asks.clear();
        std::mem::replace(&mut self.stopping, true)
    }

    /// A question can be shown now.
    pub fn waits(&self) -> bool {
        self.busy && !self.stopping
    }

    /// The next text starts a new paragraph.
    pub fn paragraph(&mut self) {
        self.fresh = true;
    }

    pub fn end(&mut self, problem: Option<String>) {
        self.busy = false;
        self.asks.clear();
        self.problem = if self.stopping { None } else { problem };
        self.stopping = false;
    }

    pub fn failed(&mut self, why: &str) {
        self.end(Some(why.into()));
    }

    /// The process is gone. Between messages that is nothing to tell.
    pub fn lost(&mut self) {
        if self.busy {
            self.end(Some(LOST.into()));
        }
    }

    /// Takes the question off the screen; None when it isn't there any more.
    pub fn answered(&mut self, id: &str) -> Option<Value> {
        let i = self.asks.iter().position(|a| a.id == id)?;
        Some(self.asks.remove(i).input)
    }

    pub fn add_text(&mut self, more: &str) {
        match self.turns.last_mut() {
            Some(t) if !t.mine => {
                if std::mem::take(&mut self.fresh) {
                    t.text.push_str("\n\n");
                }
                t.text.push_str(more);
            }
            _ => {
                self.fresh = false;
                self.push(false, more);
            }
        }
    }

    pub fn line(&mut self, v: &Value) -> Heard {
        match text(v, "type") {
            "system" if v["subtype"] == "init" => {
                if v["apiKeySource"].as_str().is_some_and(|k| k != "none") {
                    self.failed(PAID);
                    return Heard::Ended;
                }
                Heard::Session(text(v, "session_id").into())
            }
            "stream_event" => {
                let e = &v["event"];
                match text(e, "type") {
                    "content_block_delta" if e["delta"]["text"].is_string() => {
                        self.add_text(text(&e["delta"], "text"));
                        Heard::Text
                    }
                    "content_block_stop" => {
                        self.fresh = true;
                        Heard::Changed
                    }
                    _ => Heard::Nothing,
                }
            }
            "assistant" if v["error"] == "authentication_failed" => {
                self.failed(SIGN_IN);
                Heard::Changed
            }
            "control_request" => {
                let (id, r) = (text(v, "request_id"), &v["request"]);
                if r["subtype"] != "can_use_tool" || self.stopping || !self.busy {
                    return Heard::Reply(json!({"type": "control_response", "response": {
                        "subtype": "error", "request_id": id, "error": "Not available here"
                    }}));
                }
                let (title, detail) = describe(text(r, "tool_name"), &r["input"]);
                self.asks.push(Ask {
                    id: id.into(),
                    title,
                    detail,
                    input: r["input"].clone(),
                });
                Heard::Asks
            }
            "control_cancel_request" => match self.answered(text(v, "request_id")) {
                Some(_) => Heard::Changed,
                None => Heard::Nothing,
            },
            // the sign-in problem was told already
            "result" if !self.busy => Heard::Done,
            "result" => {
                let failed = v["is_error"] == true;
                let why = v["errors"][0].as_str().unwrap_or(text(v, "result"));
                if failed && why.starts_with("No conversation found") {
                    return Heard::Gone;
                }
                // answers to slash commands come only here
                if !failed && self.turns.last().is_some_and(|t| t.mine) && !why.is_empty() {
                    self.push(false, why);
                }
                let why = if why.is_empty() {
                    "Something went wrong"
                } else {
                    why
                };
                self.end(failed.then(|| why.into()));
                Heard::Done
            }
            _ => Heard::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked() -> ChatState {
        let mut c = ChatState::new();
        c.sent("hello");
        c
    }
    fn say(c: &mut ChatState, t: &str) {
        let v = json!({"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":t}}});
        assert_eq!(c.line(&v), Heard::Text);
    }
    fn wants(id: &str, tool: &str, input: Value) -> Value {
        json!({"type":"control_request","request_id":id,"request":{"subtype":"can_use_tool","tool_name":tool,"input":input}})
    }
    fn result(failed: bool, more: Value) -> Value {
        let mut v = json!({"type":"result","is_error":failed});
        v.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        v
    }

    #[test]
    fn text_grows_into_one_turn() {
        let mut c = asked();
        say(&mut c, "Hel");
        say(&mut c, "lo");
        assert_eq!(c.turns.len(), 2);
        assert_eq!(c.turns[1].text, "Hello");
        assert!(!c.turns[1].mine && c.busy);
        assert_eq!(
            c.line(&result(false, json!({"result":"Hello"}))),
            Heard::Done
        );
        assert_eq!(c.turns.len(), 2);
        assert!(!c.busy && c.problem.is_none());
    }

    #[test]
    fn an_answer_after_a_tool_starts_a_new_paragraph() {
        let mut c = asked();
        let stop = json!({"type":"stream_event","event":{"type":"content_block_stop"}});
        c.line(&stop); // a tool before any text leaves no empty lines
        say(&mut c, "One");
        c.line(&stop);
        say(&mut c, "Two");
        assert_eq!(c.turns[1].text, "One\n\nTwo");
    }

    #[test]
    fn an_answer_that_was_not_streamed_shows() {
        let mut c = asked();
        c.line(&result(false, json!({"result":"Usage: 3%"})));
        assert_eq!(c.turns[1].text, "Usage: 3%");
    }

    #[test]
    fn a_question_waits() {
        let mut c = asked();
        let input = json!({"command":"del a.txt\ndel b.txt","description":"List files"});
        assert_eq!(
            c.line(&wants("r1", "PowerShell", input.clone())),
            Heard::Asks
        );
        assert_eq!(c.asks[0].title, "Run a command");
        assert_eq!(c.asks[0].detail, "del a.txt\ndel b.txt");
        assert!(c.busy);
        assert_eq!(c.answered("other"), None);
        assert_eq!(c.asks.len(), 1);
        assert_eq!(c.answered("r1"), Some(input));
        assert_eq!(c.answered("r1"), None); // a second click
        assert!(c.asks.is_empty());
    }

    #[test]
    fn a_second_question_queues() {
        let mut c = asked();
        c.line(&wants("r1", "Bash", json!({"command":"a"})));
        c.line(&wants("r2", "Bash", json!({"command":"b"})));
        assert_eq!(c.asks[0].id, "r1");
        c.answered("r1");
        assert_eq!(c.asks[0].id, "r2");
        c.line(&json!({"type":"control_cancel_request","request_id":"r2"}));
        assert!(c.asks.is_empty());
    }

    #[test]
    fn questions_show_all_of_the_action() {
        let d = |t: &str, v: Value| describe(t, &v);
        assert_eq!(
            d("Write", json!({"file_path":"C:\\a","content":"hi"})),
            ("Write a file".into(), "C:\\a\n\nhi".into())
        );
        assert_eq!(
            d(
                "Edit",
                json!({"file_path":"C:\\a","old_string":"x","new_string":"y"})
            )
            .1,
            "C:\\a\n\nReplace:\nx\n\nWith:\ny"
        );
        assert_eq!(
            d("WebFetch", json!({"url":"https://a.b","prompt":"p"})).1,
            "https://a.b"
        );
        let (title, detail) = d("New", json!({"danger":"yes"}));
        assert_eq!(title, "Use New");
        assert!(detail.contains("danger") && detail.contains("yes"));
        assert_eq!(
            d("Bash", json!({"command":"x","run_in_background":true})),
            ("Run a command in the background".into(), "x".into())
        );
        // a changed format is shown as it is, never as an empty card
        assert!(d("Bash", json!({"cmd":"rm x"})).1.contains("rm x"));
    }

    #[test]
    fn unknown_requests_are_refused() {
        let mut c = asked();
        let v = json!({"type":"control_request","request_id":"r9","request":{"subtype":"hook_callback"}});
        let Heard::Reply(back) = c.line(&v) else {
            panic!("not refused")
        };
        assert_eq!(back["response"]["subtype"], "error");
        assert_eq!(back["response"]["request_id"], "r9");
        c.line(&wants("r0", "Bash", json!({"command":"a"})));
        c.stop(); // nothing may be asked for, or allowed, after Stop
        assert_eq!(c.answered("r0"), None);
        assert!(matches!(
            c.line(&wants("r1", "Bash", json!({"command":"a"}))),
            Heard::Reply(_)
        ));
        assert!(c.asks.is_empty());
    }

    #[test]
    fn a_lost_process_ends_the_turn() {
        let mut c = asked();
        c.line(&wants("r1", "Bash", json!({"command":"a"})));
        c.lost();
        assert!(!c.busy && c.asks.is_empty());
        assert_eq!(c.problem.as_deref(), Some(LOST));
        let mut idle = ChatState::new();
        idle.lost();
        assert!(idle.problem.is_none());
    }

    #[test]
    fn an_api_key_is_refused() {
        let init =
            |k: &str| json!({"type":"system","subtype":"init","session_id":"s","apiKeySource":k});
        let mut c = asked();
        assert_eq!(c.line(&init("none")), Heard::Session("s".into()));
        assert_eq!(c.line(&init("ANTHROPIC_API_KEY")), Heard::Ended);
        assert_eq!(c.problem.as_deref(), Some(PAID));
        assert!(!c.busy);
    }

    #[test]
    fn failures_have_words() {
        let mut c = asked();
        c.line(&json!({"type":"assistant","error":"authentication_failed"}));
        c.line(&result(true, json!({"result":"Not logged in"})));
        assert_eq!(c.problem.as_deref(), Some(SIGN_IN));

        c.sent("again");
        assert!(c.problem.is_none());
        c.line(&result(true, json!({"result":"You've hit your limit"})));
        assert_eq!(c.problem.as_deref(), Some("You've hit your limit"));

        c.sent("again");
        assert!(!c.stop());
        assert!(c.stop()); // the second press
        c.line(&result(true, json!({"errors":["aborted"]})));
        assert!(c.problem.is_none() && !c.busy);

        c.sent("again");
        let gone = json!({"errors":["No conversation found with session ID: x"]});
        assert_eq!(c.line(&result(true, gone)), Heard::Gone);
        assert!(c.busy); // it is sent once more
    }

    #[test]
    fn keeps_the_last_100_turns() {
        let mut c = ChatState::new();
        for i in 0..150 {
            c.sent(&i.to_string());
        }
        assert_eq!(c.turns.len(), 100);
        assert_eq!(c.turns[99].text, "149");
    }
}

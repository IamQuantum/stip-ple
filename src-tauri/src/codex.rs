//! ChatGPT through OpenAI's Codex, which the person installs and signs in to. It speaks JSON
//! lines like Claude Code, but has to be set up first: who is signed in, then a thread, then
//! the message. What is said never goes into logs or errors.

use crate::chat::{Ask, ChatState, Heard};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const MISSING: &str = "Codex isn't installed. In a terminal: npm install -g @openai/codex";
pub const SIGN_IN: &str = "Sign in to ChatGPT first";
const PAID: &str = "Codex is using a paid API key, not your ChatGPT account.";
const UNSEEN: &str = "ChatGPT used something stip·ple can't show you, so it was stopped.";
const LOOSE: &str = "Codex wouldn't promise to ask you first, so it wasn't used.";
const USED_UP: &str = "You've used what your ChatGPT plan includes for now.";

/// These act or read without a question, or start others that do.
const OFF: [&str; 13] = [
    "apps",
    "browser_use",
    "browser_use_external",
    "computer_use",
    "goals",
    "guardian_approval",
    "hooks",
    "image_generation",
    "in_app_browser",
    "plugins",
    "remote_plugin",
    "skill_mcp_dependency_install",
    "view_image",
];

fn find(path: &str, exists: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    // npm puts a script on the PATH; the program is further down
    let npm = |cpu, target| {
        format!(
            r"node_modules\@openai\codex\node_modules\@openai\codex-win32-{cpu}\vendor\{target}-pc-windows-msvc\bin\codex.exe"
        )
    };
    let places = [
        "codex.exe".to_string(),
        npm("x64", "x86_64"),
        npm("arm64", "aarch64"),
    ];
    path.split(';')
        .filter(|p| !p.is_empty())
        .flat_map(|dir| places.iter().map(move |p| Path::new(dir).join(p)))
        .find(|p| exists(p))
}

pub fn program() -> Option<PathBuf> {
    find(&std::env::var("PATH").unwrap_or_default(), Path::is_file)
}

/// One run of Codex.
pub struct Codex {
    dir: String,
    /// The thread to go on with.
    resume: Option<String>,
    thread: Option<String>,
    turn: String,
    prompt: String,
    /// What each file change would do: its question doesn't say.
    changes: HashMap<String, Value>,
    /// The file changes being asked about, and their questions.
    asked: HashMap<String, String>,
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

/// All of a file change; None when a part of it is not understood.
fn describe(changes: &Value) -> Option<(String, String)> {
    let all = changes.as_array().filter(|a| !a.is_empty())?;
    let mut parts = Vec::new();
    let mut title = "";
    for c in all {
        let (path, diff) = (c["path"].as_str()?, c["diff"].as_str()?);
        let moved = &c["kind"]["move_path"];
        let head = match (c["kind"]["type"].as_str()?, moved) {
            ("add", Value::Null) => {
                title = "Write a file";
                path.to_string()
            }
            ("delete", Value::Null) => {
                title = "Delete a file";
                format!("Delete {path}")
            }
            ("update", Value::Null) => {
                title = "Change a file";
                path.to_string()
            }
            ("update", Value::String(to)) => {
                title = "Change and move a file";
                format!("{path}\nmoves to\n{to}")
            }
            _ => return None,
        };
        parts.push(format!("{head}\n\n{diff}"));
    }
    let title = match all.len() {
        1 => title.into(),
        n => format!("Change {n} files"),
    };
    Some((title, parts.join("\n\n")))
}

pub fn answer(id: &Value, allow: bool) -> Value {
    json!({"id": id, "result": {"decision": if allow { "accept" } else { "decline" }}})
}

impl Codex {
    pub fn new(dir: &Path, resume: Option<&str>) -> Self {
        Codex {
            dir: dir.to_string_lossy().into(),
            resume: resume.map(String::from),
            thread: None,
            turn: String::new(),
            prompt: String::new(),
            changes: HashMap::new(),
            asked: HashMap::new(),
        }
    }

    /// The lines that send a message, or that begin the setting up.
    pub fn say(&mut self, prompt: &str) -> Vec<Value> {
        self.prompt = prompt.into();
        if self.thread.is_some() {
            return vec![self.start_turn()];
        }
        vec![
            json!({"id": "hello", "method": "initialize", "params": {"clientInfo": {
                "name": "stip-ple", "title": "stip·ple", "version": env!("CARGO_PKG_VERSION")
            }}}),
            json!({"method": "initialized"}),
            json!({"id": "account", "method": "account/read", "params": {}}),
        ]
    }

    pub fn start_turn(&mut self) -> Value {
        self.turn.clear();
        self.changes.clear();
        self.asked.clear();
        json!({"id": "turn", "method": "turn/start", "params": {
            "threadId": self.thread,
            "input": [{"type": "text", "text": self.prompt, "text_elements": []}]
        }})
    }

    fn start_thread(&self) -> Value {
        let mut config: serde_json::Map<String, Value> = OFF
            .iter()
            .map(|f| (format!("features.{f}"), json!(false)))
            .collect();
        config.insert("web_search".into(), json!("disabled"));
        config.insert("agents.enabled".into(), json!(false));
        let mut params = json!({
            "cwd": self.dir,
            // everything is asked, and by the person, not by another model
            "approvalPolicy": "untrusted",
            "approvalsReviewer": "user",
            "sandbox": "read-only",
            "config": config,
            "developerInstructions": "You answer in a small panel on the person's Windows desktop. Be brief. Plain text, no Markdown.",
        });
        let method = match &self.resume {
            Some(id) => {
                params["threadId"] = json!(id);
                params["excludeTurns"] = json!(true);
                "thread/resume"
            }
            None => "thread/start",
        };
        json!({"id": "thread", "method": method, "params": params})
    }

    /// None before Codex has said which turn it is.
    pub fn stop(&self) -> Option<Value> {
        let thread = self.thread.as_ref().filter(|_| !self.turn.is_empty())?;
        Some(json!({"id": "stop", "method": "turn/interrupt", "params": {
            "threadId": thread, "turnId": self.turn
        }}))
    }

    pub fn line(&mut self, c: &mut ChatState, v: &Value) -> Heard {
        match (v["method"].as_str(), v.get("id")) {
            (None, _) => self.reply(c, v),
            (Some(method), Some(id)) => self.question(c, method, id, &v["params"]),
            (Some(method), None) => self.news(c, method, &v["params"]),
        }
    }

    fn reply(&mut self, c: &mut ChatState, v: &Value) -> Heard {
        let r = &v["result"];
        let failed = |c: &mut ChatState, why: &str| {
            c.failed(why);
            Heard::Ended
        };
        let error = || match text(&v["error"], "message") {
            "" => "Something went wrong".to_string(),
            why => why.to_string(),
        };
        match text(v, "id") {
            "account" => match r["account"]["type"].as_str() {
                Some("chatgpt") => Heard::Reply(self.start_thread()),
                Some(_) => failed(c, PAID),
                None => failed(c, SIGN_IN),
            },
            "thread" if v["error"].is_object() && self.resume.is_some() => Heard::Gone,
            "thread" if v["error"].is_object() => failed(c, &error()),
            // a company's rules could have changed what was asked for
            "thread"
                if r["approvalPolicy"] != "untrusted"
                    || r["approvalsReviewer"] != "user"
                    || r["sandbox"]["type"] != "readOnly" =>
            {
                failed(c, LOOSE)
            }
            "thread" => match r["thread"]["id"].as_str() {
                Some(id) => {
                    self.thread = Some(id.into());
                    Heard::Session(id.into())
                }
                None => failed(c, &error()),
            },
            "turn" if v["error"].is_object() => failed(c, &error()),
            "turn" => {
                self.turn = text(&r["turn"], "id").into();
                Heard::Nothing
            }
            _ => Heard::Nothing,
        }
    }

    /// Something Codex wants to do. What can't be shown whole is refused.
    fn question(&mut self, c: &mut ChatState, method: &str, id: &Value, p: &Value) -> Heard {
        let here = c.waits() && self.thread.as_deref() == p["threadId"].as_str();
        let item = text(p, "itemId");
        let shown = match method {
            "item/commandExecution/requestApproval" => p["command"]
                .as_str()
                .filter(|s| {
                    !s.is_empty()
                        && p["kind"] == "command"
                        && p["networkApprovalContext"].is_null()
                        && p["additionalPermissions"].is_null()
                })
                .zip(p["cwd"].as_str())
                .map(|(command, cwd)| {
                    let place = if cwd == self.dir {
                        String::new()
                    } else {
                        format!("\n\nIn {cwd}")
                    };
                    ("Run a command".to_string(), format!("{command}{place}"))
                }),
            "item/fileChange/requestApproval" if p["grantRoot"].is_null() => {
                self.changes.get(item).and_then(describe)
            }
            "item/fileChange/requestApproval" => None,
            _ => {
                return Heard::Reply(json!({"id": id, "error": {
                    "code": -32601, "message": "Not available here"
                }}));
            }
        };
        let Some((title, detail)) = shown.filter(|_| here) else {
            return Heard::Reply(answer(id, false));
        };
        if method.starts_with("item/fileChange") {
            self.asked.insert(item.into(), id.to_string());
        }
        c.asks
            .push(Ask::new(id.to_string(), title, detail, id.clone()));
        Heard::Asks
    }

    /// Keeps what a file change would do. One that changes while it is asked about is refused.
    fn change(&mut self, c: &mut ChatState, item: &str, changes: &Value) -> Heard {
        let before = self.changes.insert(item.into(), changes.clone());
        if before.as_ref() == Some(changes) {
            return Heard::Nothing;
        }
        match self.asked.remove(item).and_then(|ask| c.answered(&ask)) {
            Some(id) => Heard::Reply(answer(&id, false)),
            None => Heard::Nothing,
        }
    }

    fn news(&mut self, c: &mut ChatState, method: &str, p: &Value) -> Heard {
        if self.thread.is_none() || self.thread.as_deref() != p["threadId"].as_str() {
            return Heard::Nothing;
        }
        let item = &p["item"];
        match method {
            "turn/started" => {
                self.turn = text(&p["turn"], "id").into();
                Heard::Nothing
            }
            "item/started" => match text(item, "type") {
                "fileChange" => self.change(c, text(item, "id"), &item["changes"]),
                "mcpToolCall"
                | "dynamicToolCall"
                | "collabAgentToolCall"
                | "subAgentActivity"
                | "webSearch"
                | "imageView"
                | "imageGeneration" => {
                    c.failed(UNSEEN);
                    Heard::Ended
                }
                _ => Heard::Nothing,
            },
            "item/fileChange/patchUpdated" => self.change(c, text(p, "itemId"), &p["changes"]),
            "item/agentMessage/delta" => {
                c.add_text(text(p, "delta"));
                Heard::Text
            }
            "item/completed" if item["type"] == "agentMessage" => {
                // one that came without its parts
                if c.turns.last().is_some_and(|t| t.mine) {
                    c.add_text(text(item, "text"));
                }
                c.paragraph();
                Heard::Changed
            }
            "serverRequest/resolved" => match c.answered(&p["requestId"].to_string()) {
                Some(_) => Heard::Changed,
                None => Heard::Nothing,
            },
            "turn/completed" => {
                let (turn, why) = (&p["turn"], &p["turn"]["error"]);
                let problem = (turn["status"] == "failed").then(|| {
                    match why["codexErrorInfo"].as_str() {
                        Some("usageLimitExceeded" | "rateLimitExceeded") => USED_UP,
                        Some("unauthorized") => SIGN_IN,
                        _ => why["message"].as_str().unwrap_or("Something went wrong"),
                    }
                    .to_string()
                });
                c.end(problem);
                Heard::Done
            }
            _ => Heard::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIR: &str = r"C:\chat";
    fn ready() -> (Codex, ChatState) {
        let mut c = ChatState::new();
        c.sent("hello");
        let mut x = Codex::new(Path::new(DIR), None);
        assert_eq!(x.say("hello").len(), 3);
        let account =
            json!({"id":"account","result":{"account":{"type":"chatgpt","email":"a@b.c"}}});
        let Heard::Reply(start) = x.line(&mut c, &account) else {
            panic!()
        };
        assert_eq!(start["method"], "thread/start");
        assert_eq!(start["params"]["approvalPolicy"], "untrusted");
        assert_eq!(start["params"]["config"]["features.view_image"], false);
        assert_eq!(x.line(&mut c, &thread()), Heard::Session("T".into()));
        assert_eq!(x.start_turn()["params"]["input"][0]["text"], "hello");
        x.line(&mut c, &json!({"id":"turn","result":{"turn":{"id":"U"}}}));
        (x, c)
    }
    fn thread() -> Value {
        json!({"id":"thread","result":{"thread":{"id":"T"},"approvalPolicy":"untrusted","approvalsReviewer":"user","sandbox":{"type":"readOnly"}}})
    }
    fn news(method: &str, mut p: Value) -> Value {
        p["threadId"] = json!("T");
        json!({"method": method, "params": p})
    }
    fn command(id: u32, more: Value) -> Value {
        let mut p =
            json!({"threadId":"T","kind":"command","itemId":"i","command":"del a.txt","cwd":DIR});
        p.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        json!({"id":id,"method":"item/commandExecution/requestApproval","params":p})
    }
    fn file(id: u32, item: &str) -> Value {
        json!({"id":id,"method":"item/fileChange/requestApproval","params":{"threadId":"T","itemId":item,"grantRoot":null}})
    }
    fn starts(item: &str, changes: Value) -> Value {
        news(
            "item/started",
            json!({"item":{"type":"fileChange","id":item,"changes":changes}}),
        )
    }
    fn add(diff: &str) -> Value {
        json!([{"path":r"C:\a.txt","kind":{"type":"add"},"diff":diff}])
    }

    #[test]
    fn an_answer_grows_and_ends() {
        let (mut x, mut c) = ready();
        for t in ["Hel", "lo"] {
            let v = news("item/agentMessage/delta", json!({"delta": t}));
            assert_eq!(x.line(&mut c, &v), Heard::Text);
        }
        let end = news(
            "item/completed",
            json!({"item":{"type":"agentMessage","text":"Hello"}}),
        );
        x.line(&mut c, &end);
        assert_eq!(c.turns[1].text, "Hello");
        let done = news(
            "turn/completed",
            json!({"turn":{"status":"completed","error":null}}),
        );
        assert_eq!(x.line(&mut c, &done), Heard::Done);
        assert!(!c.busy && c.problem.is_none());
        assert_eq!(x.say("more")[0]["method"], "turn/start"); // set up only once
    }

    #[test]
    fn only_a_chatgpt_account_that_asks_first_is_used() {
        for (account, why) in [
            (json!(null), SIGN_IN),
            (json!({"type":"apiKey"}), PAID),
            (json!({"type":"amazonBedrock"}), PAID),
        ] {
            let mut c = ChatState::new();
            c.sent("x");
            let mut x = Codex::new(Path::new(DIR), None);
            let v = json!({"id":"account","result":{"account":account}});
            assert_eq!(x.line(&mut c, &v), Heard::Ended);
            assert_eq!(c.problem.as_deref(), Some(why));
        }
        for (key, other) in [
            ("approvalPolicy", json!("on-request")),
            ("approvalsReviewer", json!("auto_review")),
            ("sandbox", json!({"type":"dangerFullAccess"})),
        ] {
            let mut c = ChatState::new();
            c.sent("x");
            let mut v = thread();
            v["result"][key] = other;
            let mut x = Codex::new(Path::new(DIR), None);
            assert_eq!(x.line(&mut c, &v), Heard::Ended);
            assert_eq!(c.problem.as_deref(), Some(LOOSE));
        }
    }

    #[test]
    fn a_command_waits_and_is_answered_once() {
        let (mut x, mut c) = ready();
        assert_eq!(x.line(&mut c, &command(7, json!({}))), Heard::Asks);
        assert_eq!(c.asks[0].detail, "del a.txt");
        let id = c.answered("7").unwrap();
        assert_eq!(
            answer(&id, true),
            json!({"id":7,"result":{"decision":"accept"}})
        );
        assert!(c.answered("7").is_none());
        x.line(&mut c, &command(8, json!({"cwd":r"C:\Windows"})));
        assert_eq!(c.asks[0].detail, "del a.txt\n\nIn C:\\Windows");
        let gone = news("serverRequest/resolved", json!({"requestId": 8}));
        assert_eq!(x.line(&mut c, &gone), Heard::Changed);
        assert!(c.asks.is_empty());
    }

    #[test]
    fn what_cannot_be_shown_whole_is_refused() {
        let (mut x, mut c) = ready();
        let no = |id: u32| Heard::Reply(answer(&json!(id), false));
        for more in [
            json!({"command":null}),
            json!({"command":""}),
            json!({"kind":"writeStdin"}),
            json!({"networkApprovalContext":{"host":"a.b"}}),
            json!({"additionalPermissions":{"network":true}}),
            json!({"cwd":null}),
            json!({"threadId":"other"}),
        ] {
            assert_eq!(x.line(&mut c, &command(1, more)), no(1));
        }
        // a change nobody described, or only in part
        assert_eq!(x.line(&mut c, &file(2, "f")), no(2));
        for changes in [
            json!([]),
            json!([{"path":"a","kind":{"type":"later"},"diff":""}]),
            json!([{"path":"a","kind":{"type":"add"}}]),
        ] {
            x.line(&mut c, &starts("f", changes));
            assert_eq!(x.line(&mut c, &file(3, "f")), no(3));
        }
        for method in ["item/permissions/requestApproval", "item/tool/call"] {
            let v = json!({"id":4,"method":method,"params":{"threadId":"T"}});
            let Heard::Reply(back) = x.line(&mut c, &v) else {
                panic!()
            };
            assert!(back["error"].is_object() && back.get("result").is_none());
        }
        c.stop();
        assert_eq!(x.line(&mut c, &command(5, json!({}))), no(5));
        assert!(c.asks.is_empty());
    }

    #[test]
    fn a_file_change_is_shown_whole_and_refused_if_it_changes() {
        let (mut x, mut c) = ready();
        x.line(&mut c, &starts("f", add("hi\n")));
        assert_eq!(x.line(&mut c, &file(1, "f")), Heard::Asks);
        assert_eq!(c.asks[0].title, "Write a file");
        assert_eq!(c.asks[0].detail, "C:\\a.txt\n\nhi\n");
        let same = news(
            "item/fileChange/patchUpdated",
            json!({"itemId":"f","changes":add("hi\n")}),
        );
        assert_eq!(x.line(&mut c, &same), Heard::Nothing);
        let other = news(
            "item/fileChange/patchUpdated",
            json!({"itemId":"f","changes":add("bad\n")}),
        );
        assert_eq!(
            x.line(&mut c, &other),
            Heard::Reply(answer(&json!(1), false))
        );
        assert!(c.asks.is_empty());

        let two = json!([
            {"path":"a","kind":{"type":"update","move_path":"b"},"diff":"-x\n+y"},
            {"path":"c","kind":{"type":"delete"},"diff":"z"},
        ]);
        x.line(&mut c, &starts("g", two));
        x.line(&mut c, &file(2, "g"));
        assert_eq!(c.asks[0].title, "Change 2 files");
        assert_eq!(
            c.asks[0].detail,
            "a\nmoves to\nb\n\n-x\n+y\n\nDelete c\n\nz"
        );
    }

    #[test]
    fn a_tool_that_never_asks_ends_it() {
        for kind in ["webSearch", "mcpToolCall", "imageView"] {
            let (mut x, mut c) = ready();
            let v = news("item/started", json!({"item":{"type":kind,"id":"i"}}));
            assert_eq!(x.line(&mut c, &v), Heard::Ended);
            assert_eq!(c.problem.as_deref(), Some(UNSEEN));
        }
    }

    #[test]
    fn a_failure_is_told_in_plain_words() {
        for (info, message, told) in [
            (json!("usageLimitExceeded"), "x", USED_UP),
            (json!("unauthorized"), "x", SIGN_IN),
            (
                json!({"httpConnectionFailed":{}}),
                "No network",
                "No network",
            ),
        ] {
            let (mut x, mut c) = ready();
            let error = json!({"message":message,"codexErrorInfo":info});
            let v = news(
                "turn/completed",
                json!({"turn":{"status":"failed","error":error}}),
            );
            assert_eq!(x.line(&mut c, &v), Heard::Done);
            assert_eq!(c.problem.as_deref(), Some(told));
        }
    }

    #[test]
    fn goes_on_with_a_thread_or_starts_a_new_one() {
        let mut c = ChatState::new();
        c.sent("x");
        let mut x = Codex::new(Path::new(DIR), Some("old"));
        let account = json!({"id":"account","result":{"account":{"type":"chatgpt"}}});
        let Heard::Reply(v) = x.line(&mut c, &account) else {
            panic!()
        };
        assert_eq!(v["method"], "thread/resume");
        assert_eq!(v["params"]["threadId"], "old");
        assert_eq!(v["params"]["approvalPolicy"], "untrusted");
        assert!(x.stop().is_none());
        let gone = json!({"id":"thread","error":{"message":"no rollout found"}});
        assert_eq!(x.line(&mut c, &gone), Heard::Gone);
        assert!(c.busy); // the message is sent again
    }

    #[test]
    fn finds_the_program_behind_npm() {
        let exe = r"C:\npm\node_modules\@openai\codex\node_modules\@openai\codex-win32-x64\vendor\x86_64-pc-windows-msvc\bin\codex.exe";
        let at = |there: &'static str| find(r"C:\one;;C:\npm", move |p| p == Path::new(there));
        assert_eq!(at(exe).as_deref(), Some(Path::new(exe)));
        assert!(at(r"C:\one\codex.exe").is_some());
        assert!(at(r"C:\npm\codex.cmd").is_none());
    }
}

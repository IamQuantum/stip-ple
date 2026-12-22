//! Runs the person's own Claude Code, which is signed in already, and talks to it in JSON lines.
//! It runs only while a conversation is in use. What is said never goes into logs or errors.

use crate::chat::{ChatState, Heard, SIGN_IN};
use crate::{sheet, store};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject,
};
use windows::Win32::System::Threading::{CREATE_NEW_CONSOLE, CREATE_NO_WINDOW};
use windows::core::Owned;

const MISSING: &str = "Claude Code isn't installed";
/// Where the conversation to go on with is kept.
const SESSION: &str = "claude-session";
/// How long it stays ready after an answer.
const IDLE: Duration = Duration::from_secs(5 * 60);
/// How often a growing answer is sent to the page.
const TEXT_EVERY: Duration = Duration::from_millis(50);

fn find(path: &str, home: &str, exists: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let own = Path::new(home).join(".local").join("bin");
    std::iter::once(own)
        .chain(path.split(';').filter(|p| !p.is_empty()).map(PathBuf::from))
        .map(|dir| dir.join("claude.exe"))
        .find(|p| exists(p))
}

/// An API key in the environment would be used instead of the subscription.
fn keep_var(name: &str) -> bool {
    let name = name.to_uppercase();
    !name.starts_with("CLAUDE") && !name.starts_with("ANTHROPIC")
}

/// The person's own settings stay out: a rule there could allow something nobody was asked about.
fn args(resume: Option<&str>) -> Vec<String> {
    let mut a: Vec<String> = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        "--permission-prompt-tool",
        "stdio",
        "--permission-mode",
        "default",
        "--setting-sources",
        "",
        "--strict-mcp-config",
        "--tools",
        "Bash,PowerShell,Read,Edit,Write,Glob,Grep,WebSearch,WebFetch",
        "--append-system-prompt",
        "You answer in a small panel on the person's Windows desktop. Be brief. Plain text, no Markdown.",
    ]
    .map(String::from)
    .to_vec();
    if let Some(id) = resume {
        a.extend(["--resume".into(), id.into()]);
    }
    a
}

/// Claude Code with a clean environment, in the given folder.
fn command(dir: &Path) -> Option<Command> {
    let var = |n: &str| std::env::var(n).unwrap_or_default();
    let mut c = Command::new(find(&var("PATH"), &var("USERPROFILE"), Path::is_file)?);
    for (name, _) in std::env::vars_os() {
        if !keep_var(&name.to_string_lossy()) {
            c.env_remove(name);
        }
    }
    c.current_dir(dir);
    Some(c)
}

/// Dropping it ends Claude Code at once.
struct Process {
    input: ChildStdin,
    _job: Owned<HANDLE>,
}

// the job's handle can be closed from any thread
unsafe impl Send for Process {}

impl Process {
    fn start(
        resume: Option<&str>,
        mut on_line: impl FnMut(String) + Send + 'static,
        on_exit: impl FnOnce() + Send + 'static,
    ) -> Result<Process, String> {
        let failed = |_| "Claude Code didn't start".to_string();
        let base = std::env::var_os("APPDATA").unwrap_or_default();
        let dir = PathBuf::from(base).join("stip-ple").join("claude");
        std::fs::create_dir_all(&dir).map_err(failed)?;
        let job = unsafe { job() }.map_err(|e| failed(e.into()))?;
        let mut child = command(&dir)
            .ok_or(MISSING)?
            .args(args(resume))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW.0)
            .spawn()
            .map_err(failed)?;
        if let Err(e) = unsafe { AssignProcessToJobObject(*job, HANDLE(child.as_raw_handle())) } {
            let _ = child.kill();
            return Err(failed(e.into()));
        }
        let (Some(input), Some(out)) = (child.stdin.take(), child.stdout.take()) else {
            return Err("Claude Code didn't start".into());
        };
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines() {
                let Ok(line) = line else { break };
                on_line(line);
            }
            on_exit();
        });
        Ok(Process { input, _job: job })
    }

    fn send(&mut self, line: &Value) -> bool {
        writeln!(self.input, "{line}")
            .and_then(|_| self.input.flush())
            .is_ok()
    }
}

/// Ends Claude Code when stip·ple ends, however that happens. The programs Claude was allowed
/// to open are not part of it: they stay.
unsafe fn job() -> windows::core::Result<Owned<HANDLE>> {
    unsafe {
        let job = Owned::new(CreateJobObjectW(None, None)?);
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags =
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK;
        SetInformationJobObject(
            *job,
            JobObjectExtendedLimitInformation,
            (&raw const info).cast(),
            size_of_val(&info) as u32,
        )?;
        Ok(job)
    }
}

struct Chat {
    state: ChatState,
    process: Option<Process>,
    /// Counts processes and messages: what an older one still says is ignored.
    run: u64,
    message: u64,
    /// The last message, in case it has to be sent to a new conversation.
    prompt: String,
    told: Option<Instant>,
    waiting: bool,
}

static CHAT: Mutex<Chat> = Mutex::new(Chat {
    state: ChatState::new(),
    process: None,
    run: 0,
    message: 0,
    prompt: String::new(),
    told: None,
    waiting: false,
});

impl Chat {
    fn end_process(&mut self) {
        self.run += 1;
        self.process = None;
    }

    fn tell(&mut self, app: &AppHandle) {
        self.told = Some(Instant::now());
        if sheet::showing() {
            let _ = app.emit("chat", &self.state);
        }
        // the bar keeps a dot while a question waits
        let waiting = !self.state.asks.is_empty();
        if self.waiting != waiting {
            self.waiting = waiting;
            let _ = app.emit("chat-waiting", waiting);
        }
    }

    /// Sends the prompt, starting Claude Code first if it isn't running.
    fn deliver(&mut self, app: &AppHandle) {
        if self.process.is_none() {
            let id = store::setting(SESSION);
            self.run += 1;
            let run = self.run;
            let (a, b) = (app.clone(), app.clone());
            let started = Process::start(
                Some(id.as_str()).filter(|id| !id.is_empty()),
                move |line| heard(&a, run, &line),
                move || {
                    let mut c = CHAT.lock().unwrap();
                    if c.run == run {
                        c.process = None;
                        c.state.lost();
                        c.tell(&b);
                    }
                },
            );
            match started {
                Ok(p) => self.process = Some(p),
                Err(why) => return self.state.failed(&why),
            }
        }
        let line = json!({"type": "user", "message": {"role": "user", "content": self.prompt}});
        if !self.send(&line) {
            self.end_process();
            self.state.lost();
        }
    }

    fn send(&mut self, line: &Value) -> bool {
        self.process.as_mut().is_some_and(|p| p.send(line))
    }
}

fn heard(app: &AppHandle, run: u64, line: &str) {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return;
    };
    let mut c = CHAT.lock().unwrap();
    if c.run != run {
        return;
    }
    let alert = |kind: &str| {
        if !sheet::showing() {
            let _ = app.emit("chat-alert", kind);
        }
    };
    match c.state.line(&v) {
        Heard::Nothing => return,
        Heard::Text if c.told.is_some_and(|t| t.elapsed() < TEXT_EVERY) => return,
        Heard::Text | Heard::Changed => {}
        Heard::Session(id) => {
            if store::setting(SESSION) != id {
                store::set_setting(SESSION, &id);
            }
            return;
        }
        Heard::Refuse(back) => {
            c.send(&back);
            return;
        }
        Heard::Asks => alert("asks"),
        Heard::Paid => c.end_process(),
        Heard::Gone => {
            c.end_process();
            store::set_setting(SESSION, "");
            c.deliver(app);
        }
        Heard::Done => {
            alert("done");
            if c.state.problem.is_some() {
                c.end_process(); // the next message starts clean, for one after signing in
            } else {
                end_when_unused(c.message);
            }
        }
    }
    c.tell(app);
}

fn end_when_unused(message: u64) {
    std::thread::spawn(move || {
        std::thread::sleep(IDLE);
        let mut c = CHAT.lock().unwrap();
        if c.message == message && !c.state.busy {
            c.end_process();
        }
    });
}

#[tauri::command]
pub async fn chat() -> ChatState {
    let mut c = CHAT.lock().unwrap();
    c.state.earlier = c.state.turns.is_empty() && !store::setting(SESSION).is_empty();
    c.state.clone()
}

#[tauri::command]
pub async fn chat_send(app: AppHandle, text: String) {
    let mut c = CHAT.lock().unwrap();
    let text = text.trim();
    if text.is_empty() || c.state.busy {
        return;
    }
    c.state.sent(text);
    c.prompt = text.into();
    c.message += 1;
    c.deliver(&app);
    c.tell(&app);
}

/// Allows or refuses one action, exactly as it was shown.
#[tauri::command]
pub async fn chat_answer(app: AppHandle, id: String, allow: bool) {
    let mut c = CHAT.lock().unwrap();
    let Some(input) = c.state.answered(&id) else {
        return;
    };
    let answer = if allow {
        json!({"behavior": "allow", "updatedInput": input})
    } else {
        json!({"behavior": "deny", "message": "The person said no."})
    };
    c.send(&json!({"type": "control_response", "response": {
        "subtype": "success", "request_id": id, "response": answer
    }}));
    c.tell(&app);
}

/// Asks it to stop; a second time ends it.
#[tauri::command]
pub async fn chat_stop(app: AppHandle) {
    let mut c = CHAT.lock().unwrap();
    if !c.state.busy {
        return;
    }
    let asked = c.state.stop();
    let line = json!({"type": "control_request", "request_id": "stop", "request": {"subtype": "interrupt"}});
    if asked || !c.send(&line) {
        c.end_process();
        c.state.lost();
    }
    c.tell(&app);
}

#[tauri::command]
pub async fn chat_new(app: AppHandle) {
    let mut c = CHAT.lock().unwrap();
    c.end_process();
    c.message += 1;
    c.state = ChatState::new();
    store::set_setting(SESSION, "");
    c.tell(&app);
}

/// Claude Code's own sign-in, in its own window.
#[tauri::command]
pub async fn chat_sign_in() -> Result<(), String> {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    command(Path::new(&home))
        .ok_or(MISSING)?
        .args(["auth", "login"])
        .creation_flags(CREATE_NEW_CONSOLE.0)
        .spawn()
        .map(drop)
        .map_err(|_| SIGN_IN.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn finds_the_program() {
        let at = |there: &'static str| {
            find(r"C:\one;;C:\two", r"C:\me", move |p| p == Path::new(there))
                .map(|p| p.display().to_string())
        };
        let own = r"C:\me\.local\bin\claude.exe";
        assert_eq!(at(own).as_deref(), Some(own));
        assert_eq!(
            at(r"C:\two\claude.exe").as_deref(),
            Some(r"C:\two\claude.exe")
        );
        assert_eq!(at(r"C:\two\claude.cmd"), None);
        let all = find(r"C:\one", r"C:\me", |_| true).unwrap();
        assert_eq!(all, Path::new(own));
    }

    #[test]
    fn environment_is_clean() {
        assert!(!keep_var("ANTHROPIC_API_KEY"));
        assert!(!keep_var("claude_x"));
        assert!(keep_var("PATH"));
    }

    #[test]
    fn resumes_a_conversation() {
        let next = |a: &[String], k: &str| a[a.iter().position(|x| x == k).unwrap() + 1].clone();
        let new = args(None);
        assert!(!new.contains(&"--resume".to_string()));
        assert_eq!(next(&new, "--setting-sources"), "");
        assert_eq!(next(&new, "--permission-mode"), "default");
        assert!(args(Some("abc")).ends_with(&["--resume".into(), "abc".into()]));
    }

    /// Asks for a file, says no: one real message, so it uses the subscription a little.
    #[test]
    #[ignore = "starts Claude Code"]
    fn live_a_refused_file_is_not_made_and_nothing_stays() {
        let file = std::env::temp_dir().join("stip-ple-live-test.txt");
        let (tx, rx) = channel();
        let mut p = Process::start(None, move |l| drop(tx.send(Some(l))), || {}).unwrap();
        let mut c = ChatState::new();
        c.sent("x");
        let ask = format!(
            "Create the file {} containing hi. If refused, reply: no",
            file.display()
        );
        p.send(&json!({"type":"user","message":{"role":"user","content":ask}}));
        let mut asked = 0;
        loop {
            let line = rx.recv_timeout(Duration::from_secs(60)).unwrap().unwrap();
            match c.line(&serde_json::from_str(&line).unwrap()) {
                Heard::Asks => {
                    asked += 1;
                    let id = c.asks[0].id.clone();
                    assert!(c.answered(&id).is_some());
                    p.send(&json!({"type":"control_response","response":{"subtype":"success","request_id":id,"response":{"behavior":"deny","message":"The person said no."}}}));
                }
                Heard::Done => break,
                _ => {}
            }
        }
        assert!(asked > 0 && !file.exists() && c.problem.is_none());
        drop(p);
        // the pipe closes only once the program is gone
        while rx.recv_timeout(Duration::from_secs(5)).is_ok() {}
        assert!(matches!(
            rx.try_recv(),
            Err(std::sync::mpsc::TryRecvError::Disconnected)
        ));
    }
}

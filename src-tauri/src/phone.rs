//! What the phone is doing, as KDE Connect last said. Kept in memory only.

use serde::Serialize;

/// How many notifications the Phone tab shows.
const KEEP: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Link {
    /// KDE Connect isn't running.
    Off,
    /// It runs, but the phone isn't connected to it.
    Away,
    On,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Battery {
    pub level: u8,
    pub charging: bool,
}

#[derive(Clone, Serialize)]
pub struct Alert {
    pub id: String,
    pub app: String,
    pub text: String,
    /// When stip·ple saw it arrive; not known for what was already on the phone.
    pub time: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct PhoneState {
    pub link: Link,
    pub name: String,
    pub battery: Option<Battery>,
    /// Newest first.
    pub alerts: Vec<Alert>,
    /// Apps with something new since the Phone tab was last open, newest first.
    pub unread: Vec<String>,
}

/// The apps the Phone tab shows; None for every other one.
pub fn app_label(app_name: &str) -> Option<&'static str> {
    let name = app_name.to_lowercase();
    [
        ("whatsapp", "WHATSAPP"),
        ("instagram", "INSTAGRAM"),
        ("gmail", "GMAIL"),
    ]
    .into_iter()
    .find_map(|(start, label)| name.starts_with(start).then_some(label))
}

/// The ticker is one plain line with the newest message; the text can be HTML with all of them.
pub fn alert_text(ticker: &str, title: &str, text: &str) -> String {
    if !ticker.trim().is_empty() {
        return crate::clipboard::preview(ticker);
    }
    let both = [title.trim(), text.trim()];
    let parts: Vec<_> = both.into_iter().filter(|p| !p.is_empty()).collect();
    crate::clipboard::preview(&parts.join(": "))
}

pub fn missed_call(event: &str, number: &str, contact: &str) -> Option<String> {
    let who = if contact.is_empty() { number } else { contact };
    (event == "missedCall").then(|| {
        if who.is_empty() {
            "Missed call".into()
        } else {
            crate::clipboard::preview(&format!("Missed call · {who}"))
        }
    })
}

impl PhoneState {
    pub const fn new() -> Self {
        PhoneState {
            link: Link::Off,
            name: String::new(),
            battery: None,
            alerts: Vec::new(),
            unread: Vec::new(),
        }
    }

    pub fn reachable(&mut self, on: bool) {
        self.link = if on { Link::On } else { Link::Away };
        if !on {
            self.battery = None;
            self.clear();
        }
    }

    /// KDE Connect says -1 while it doesn't know.
    pub fn battery(&mut self, level: i32, charging: bool) {
        self.battery = (level >= 0).then(|| Battery {
            level: level.min(100) as u8,
            charging,
        });
    }

    /// True when it is news: a fresh one, or new text in one already shown.
    pub fn posted(&mut self, a: Alert, fresh: bool) -> bool {
        let known = self.alerts.iter().position(|b| b.id == a.id);
        if known.is_some_and(|i| self.alerts[i].text == a.text) {
            return false;
        }
        if let Some(i) = known {
            self.alerts.remove(i);
        }
        if fresh {
            self.unread.retain(|u| *u != a.app);
            self.unread.insert(0, a.app.clone());
        }
        self.alerts.insert(0, a);
        self.alerts.truncate(KEEP);
        fresh
    }

    pub fn removed(&mut self, id: &str) {
        let Some(i) = self.alerts.iter().position(|a| a.id == id) else {
            return;
        };
        let gone = self.alerts.remove(i);
        if !self.alerts.iter().any(|a| a.app == gone.app) {
            self.unread.retain(|u| *u != gone.app);
        }
    }

    pub fn clear(&mut self) {
        self.alerts.clear();
        self.unread.clear();
    }

    pub fn seen(&mut self) {
        self.unread.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alert(id: &str, app: &str, text: &str) -> Alert {
        Alert {
            id: id.into(),
            app: app.into(),
            text: text.into(),
            time: None,
        }
    }
    fn on() -> PhoneState {
        let mut s = PhoneState::new();
        s.reachable(true);
        s
    }

    #[test]
    fn other_apps_are_ignored() {
        assert_eq!(app_label("YouTube"), None);
        assert_eq!(app_label("WhatsApp Business"), Some("WHATSAPP"));
        assert_eq!(app_label("gmail"), Some("GMAIL"));
        assert_eq!(app_label("Instagram"), Some("INSTAGRAM"));
        assert_eq!(app_label("ÀÀÀÀÀ"), None);
    }

    #[test]
    fn keeps_four_newest() {
        let mut s = on();
        for i in 0..6 {
            s.posted(alert(&i.to_string(), "GMAIL", "x"), true);
        }
        let ids: Vec<_> = s.alerts.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["5", "4", "3", "2"]);
    }

    #[test]
    fn one_dot_per_app() {
        let mut s = on();
        for i in 0..3 {
            s.posted(alert(&i.to_string(), "WHATSAPP", "x"), true);
        }
        s.posted(alert("g", "GMAIL", "x"), true);
        assert_eq!(s.unread, ["GMAIL", "WHATSAPP"]);
        s.seen();
        assert!(s.unread.is_empty());
        assert_eq!(s.alerts.len(), 4);
    }

    #[test]
    fn posted_pulses_only_when_fresh() {
        let mut s = on();
        assert!(!s.posted(alert("a", "GMAIL", "x"), false));
        assert!(s.unread.is_empty());
        assert!(s.posted(alert("b", "GMAIL", "x"), true));
    }

    #[test]
    fn same_id_replaces_and_pulses_only_for_new_text() {
        let mut s = on();
        s.posted(alert("a", "WHATSAPP", "one"), true);
        assert!(!s.posted(alert("a", "WHATSAPP", "one"), true));
        assert!(s.posted(alert("a", "WHATSAPP", "two"), true));
        assert_eq!(s.alerts.len(), 1);
        assert_eq!(s.alerts[0].text, "two");
    }

    #[test]
    fn dismissing_the_last_one_clears_its_dot() {
        let mut s = on();
        s.posted(alert("a", "WHATSAPP", "one"), true);
        s.posted(alert("b", "WHATSAPP", "two"), true);
        s.removed("a");
        assert_eq!(s.unread, ["WHATSAPP"]);
        s.removed("b");
        assert!(s.unread.is_empty() && s.alerts.is_empty());
    }

    #[test]
    fn unreachable_clears_battery_and_list() {
        let mut s = on();
        s.battery(72, false);
        s.posted(alert("a", "GMAIL", "x"), true);
        s.reachable(false);
        assert_eq!(s.link, Link::Away);
        assert_eq!(s.battery, None);
        assert!(s.alerts.is_empty() && s.unread.is_empty());
    }

    #[test]
    fn missed_calls_have_words() {
        let missed = |n, c| missed_call("missedCall", n, c);
        assert_eq!(missed("+91", "Rahul").unwrap(), "Missed call · Rahul");
        assert_eq!(missed("+91 98", "").unwrap(), "Missed call · +91 98");
        assert_eq!(missed("", "").unwrap(), "Missed call");
        assert_eq!(missed_call("ringing", "x", "y"), None);
    }

    #[test]
    fn battery_is_clamped_and_unknown_is_none() {
        let mut s = on();
        s.battery(140, true);
        assert_eq!(s.battery.unwrap().level, 100);
        s.battery(-1, false); // KDE Connect's "not known yet"
        assert_eq!(s.battery, None);
    }

    #[test]
    fn alert_text_joins_what_there_is() {
        assert_eq!(alert_text("", "Mum", "Call me"), "Mum: Call me");
        assert_eq!(alert_text("", "", "Call\n me"), "Call me");
        assert_eq!(alert_text("", "Mum", ""), "Mum");
        // a group chat: only the ticker is plain, and has just the newest message
        let all = "<b>Asha</b>: hi<br/><b>Ravi</b>: where?";
        let ticker = "Trip (2 messages): Ravi: where?";
        assert_eq!(alert_text(ticker, "Trip (2 messages)", all), ticker);
    }
}

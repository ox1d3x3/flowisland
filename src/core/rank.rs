//! Smart sorting. Everything here runs on the device and is deterministic.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Call,
    Code,
    Security,
    Reminder,
    Message,
    System,
    General,
    Promo,
}

impl Kind {
    pub fn weight(self) -> f32 {
        match self {
            Kind::Call => 100.0,
            Kind::Code => 90.0,
            Kind::Security => 80.0,
            Kind::Reminder => 70.0,
            Kind::Message => 60.0,
            Kind::System => 40.0,
            Kind::General => 34.0,
            Kind::Promo => 10.0,
        }
    }
    /// Seconds until a notification of this kind is worth half as much.
    fn half_life(self) -> f32 {
        match self {
            Kind::Call => 600.0,
            Kind::Code => 300.0,
            Kind::Security => 43_200.0,
            Kind::Reminder => 3_600.0,
            Kind::Message => 7_200.0,
            _ => 10_800.0,
        }
    }
    /// How long the pop-up stays open, in seconds.
    pub fn show_for(self) -> f64 {
        match self {
            Kind::Call => 20.0,
            Kind::Code => 12.0,
            Kind::Security | Kind::Reminder => 10.0,
            Kind::Message => 6.5,
            Kind::System | Kind::General => 5.0,
            Kind::Promo => 3.0,
        }
    }
}

/// Lower-case words separated by single spaces, padded so phrases match whole words.
fn normalise(s: &str) -> String {
    let mut out = String::from(" ");
    for c in s.chars() {
        if c.is_alphanumeric() || c == '%' {
            out.extend(c.to_lowercase());
        } else if !out.ends_with(' ') && c != '\'' && c != '’' {
            out.push(' ');
        }
    }
    if !out.ends_with(' ') {
        out.push(' ');
    }
    out
}

fn any(text: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| {
        text.match_indices(p).any(|(i, _)| {
            text[..i].ends_with(' ') && text[i + p.len()..].starts_with(' ')
        })
    })
}

const CHAT: &[&str] = &[
    "whatsapp", "teams", "slack", "discord", "telegram", "signal", "messenger", "outlook",
    "thunderbird", "phonelink", "yourphone", "phone link", "skype", "zoom", "wechat", "viber",
    "windowscommunicationsapps",
];

pub fn classify(app_id: &str, app: &str, title: &str, body: &str) -> Kind {
    let text = normalise(&format!("{title} {body}"));
    let who = format!("{} {}", app_id.to_lowercase(), app.to_lowercase());
    if any(&text, &["incoming call", "is calling", "is calling you", "incoming video call", "incoming voice call"]) {
        return Kind::Call;
    }
    if find_code(title, body).is_some() {
        return Kind::Code;
    }
    if who.contains("securityhealth")
        || who.contains("windows.defender")
        || who.contains("windows security")
        || any(&text, &["threat found", "threats found", "malware", "new sign in", "unusual sign in", "suspicious activity"])
    {
        return Kind::Security;
    }
    if who.contains("windowsalarms")
        || who.contains("clock")
        || any(&text, &["reminder", "starts in", "starting now", "due today", "alarm"])
    {
        return Kind::Reminder;
    }
    if any(&text, &["% off", "sale ends", "flash sale", "limited time", "special offer", "unsubscribe", "newsletter", "free trial", "upgrade now", "recommended for you", "promo code", "discount code", "coupon"])
        || text.split(' ').any(|w| w.len() > 1 && w.ends_with('%') && text.contains(" off "))
    {
        return Kind::Promo;
    }
    if CHAT.iter().any(|c| who.contains(c)) {
        return Kind::Message;
    }
    if who.contains("windows.systemtoast") || who.contains("windowsupdate") || who.contains("immersivecontrolpanel") {
        return Kind::System;
    }
    Kind::General
}

/// Finds a one-time code such as `123456`, `123-456` or `G-123456`.
pub fn find_code(title: &str, body: &str) -> Option<String> {
    let raw = format!("{title} {body}");
    let text = normalise(&raw);
    if !any(&text, &["code", "otp", "passcode", "verification", "pin", "2fa", "one time password"]) {
        return None;
    }
    if any(&text, &["promo code", "discount code", "coupon code", "error code", "zip code", "postal code", "country code", "status code", "exit code", "qr code", "source code", "vs code"]) {
        return None;
    }
    let chars: Vec<char> = raw.chars().collect();
    let mut found: Vec<String> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        let mut code: String = chars[start..i].iter().collect();
        // Split groups: 123-456 or 123 456.
        if code.len() == 3 && i + 3 < chars.len() && matches!(chars[i], '-' | ' ') {
            let tail: String = chars[i + 1..].iter().take_while(|c| c.is_ascii_digit()).collect();
            if tail.len() == 3 {
                i += 4;
                code.push_str(&tail);
            }
        }
        let before = if start > 0 { chars[start - 1] } else { ' ' };
        let after = chars.get(i).copied().unwrap_or(' ');
        let after2 = chars.get(i + 1).copied().unwrap_or(' ');
        let money = matches!(before, '$' | '£' | '€' | '+' | '*' | '•' | '.' | ',' | '/' | ':');
        let glued = before.is_alphabetic()
            || after.is_alphabetic()
            || after == '%'
            || (matches!(after, '.' | ',' | ':' | '/') && after2.is_ascii_digit());
        if (4..=8).contains(&code.len()) && !money && !glued {
            found.push(code);
        }
    }
    found.iter().find(|c| c.len() == 6).or(found.first()).cloned()
}

/// What the user tends to do with each app's notifications.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Habits {
    apps: HashMap<String, (f32, f32)>,
}

impl Habits {
    pub fn record(&mut self, app_id: &str, opened: bool) {
        let e = self.apps.entry(app_id.to_string()).or_default();
        // Fade old behaviour so the ranking follows changing habits.
        e.0 *= 0.97;
        e.1 *= 0.97;
        if opened { e.0 += 1.0 } else { e.1 += 1.0 }
    }
    /// -1 (always dismissed) to 1 (always opened). Needs a few samples to move far.
    pub fn affinity(&self, app_id: &str) -> f32 {
        self.apps.get(app_id).map_or(0.0, |(o, d)| (o - d) / (o + d + 4.0))
    }
    pub fn clear(&mut self) {
        self.apps.clear();
    }
}

pub fn score(kind: Kind, affinity: f32, age_secs: f32) -> f32 {
    let base = (kind.weight() + 24.0 * affinity).max(1.0);
    base * 0.5f32.powf(age_secs.max(0.0) / kind.half_life())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies() {
        let c = |a: &str, t: &str, b: &str| classify(a, a, t, b);
        assert_eq!(c("Teams", "Sam is calling you", ""), Kind::Call);
        assert_eq!(c("WhatsApp", "Sam", "call me later"), Kind::Message);
        assert_eq!(c("Bank", "Your code is 493021", ""), Kind::Code);
        assert_eq!(c("Shop", "Flash sale", "50% off today"), Kind::Promo);
        assert_eq!(c("Shop", "Save 20% off", ""), Kind::Promo);
        assert_eq!(c("Windows.Defender", "Scan complete", ""), Kind::Security);
        assert_eq!(c("Foo", "Export finished", ""), Kind::General);
        assert_eq!(c("", "", ""), Kind::General);
    }

    #[test]
    fn codes() {
        let f = |s: &str| find_code("", s);
        assert_eq!(f("Your code is 493021."), Some("493021".into()));
        assert_eq!(f("G-829113 is your verification code"), Some("829113".into()));
        assert_eq!(f("Login code: 123-456"), Some("123456".into()));
        assert_eq!(f("Login code 123 456"), Some("123456".into()));
        assert_eq!(f("Use code 4821 before 2026"), Some("4821".into()));
        assert_eq!(f("Payment of $4500, no code"), None);
        assert_eq!(f("Meeting at 1230"), None);
        assert_eq!(f("Error code 500123"), None);
        assert_eq!(f("Pin 1234.50"), None);
        assert_eq!(f("code 123"), None);
        assert_eq!(f("code 123 "), None);
        assert_eq!(f("cödé コード 123456"), None);
    }

    #[test]
    fn order_and_learning() {
        assert!(score(Kind::Call, 0.0, 0.0) > score(Kind::Message, 0.0, 0.0));
        assert!(score(Kind::Message, 0.0, 0.0) > score(Kind::Promo, 0.0, 0.0));
        // An old code sinks below a fresh message.
        assert!(score(Kind::Code, 0.0, 1800.0) < score(Kind::Message, 0.0, 0.0));
        let mut h = Habits::default();
        assert_eq!(h.affinity("a"), 0.0);
        for _ in 0..10 {
            h.record("a", true);
            h.record("b", false);
        }
        assert!(h.affinity("a") > 0.5 && h.affinity("b") < -0.5);
        assert!(score(Kind::General, h.affinity("a"), 0.0) > score(Kind::System, 0.0, 0.0));
        for _ in 0..40 {
            h.record("a", false);
        }
        assert!(h.affinity("a") < 0.0);
        // A clock that goes backwards must not blow the score up.
        assert!(score(Kind::Call, 0.0, -1e6) <= 100.0);
    }
}

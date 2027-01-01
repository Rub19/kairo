use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static LAST: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);
const COOLDOWN: Duration = Duration::from_secs(60);

fn register() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let root = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        if let Ok((k, _)) = root.create_subkey(r"Software\Classes\AppUserModelId\Kairo") {
            let _ = k.set_value("DisplayName", &"Kairo");
        }
    });
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('\'', "''").replace('\r', " ").replace('\n', " ")
}

fn allowed(key: &str, now: Instant) -> bool {
    let mut g = LAST.lock().unwrap();
    let m = g.get_or_insert_with(HashMap::new);
    if m.get(key).is_some_and(|t| now.saturating_duration_since(*t) < COOLDOWN) {
        return false;
    }
    m.insert(key.to_string(), now);
    true
}

pub fn send(title: &str, body: &str) {
    if !crate::store::settings().desktop_alerts || crate::offscreen() || crate::net::readonly() {
        return;
    }
    if !allowed(title, Instant::now()) {
        return;
    }
    register();
    let (t, b) = (escape(title), escape(body));
    let script = format!(
        "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null; $x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml('<toast><visual><binding template=\"ToastGeneric\"><text>{t}</text><text>{b}</text></binding></visual></toast>'); [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Kairo').Show([Windows.UI.Notifications.ToastNotification]::new($x))"
    );
    let _ = Command::new("powershell").args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script]).creation_flags(0x0800_0000).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_and_throttles() {
        assert_eq!(escape("A<B>&'C'"), "A&lt;B&gt;&amp;''C''");
        let now = Instant::now();
        assert!(allowed("test-notify-key", now));
        assert!(!allowed("test-notify-key", now + Duration::from_secs(5)));
        assert!(allowed("test-notify-key", now + Duration::from_secs(65)));
    }
}

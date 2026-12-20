// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use alcard_input::Key;

fn wifi(iface: &str, ssid: &str, signal: u8) -> Row {
    Row {
        key: "",
        value: format!("{ssid} · {signal}%"),
        action: Action::Password(Operation::Wifi {
            iface: iface.into(),
            ssid: ssid.into(),
        }),
    }
}

fn list() -> Browser {
    let mut b = Browser::new();
    b.trail.push((Page::Network, 0));
    b.rows = vec![
        Row {
            key: "s.profiles",
            value: String::new(),
            action: Action::Open(Page::Profiles),
        },
        Row {
            key: "s.net_current",
            value: String::new(),
            action: Action::Caption,
        },
        Row {
            key: "",
            value: "Office · wlan0".into(),
            action: Action::Connected {
                iface: "wlan0".into(),
                uuid: "id".into(),
                active_path: "/active/42".into(),
                wifi: true,
            },
        },
        Row {
            key: "s.net_available",
            value: String::new(),
            action: Action::Caption,
        },
        wifi("wlan0", "Guest", 90),
        wifi("wlan0", "Lobby", 50),
    ];
    b
}

fn pending(b: &mut Browser) -> mpsc::Sender<ResultEvent> {
    let (tx, rx) = mpsc::channel();
    b.network.pending = Some(rx);
    tx
}

#[test]
fn refresh_follows_adapter_and_ssid_or_returns_to_saved_networks() {
    let mut b = list();
    for _ in 0..2 {
        b.graphical_key(Key::Down).unwrap();
    }
    assert_eq!(b.trail.last().unwrap().1, 4);
    let mut rows = list().rows;
    rows[4] = wifi("wlan1", "Guest", 93);
    rows.push(wifi("wlan0", "Guest", 15));
    pending(&mut b).send(ResultEvent::Rows(Ok(rows))).unwrap();
    b.poll();
    assert_eq!(b.trail.last().unwrap().1, 6);
    b.poll();
    assert!(b.network.pending.is_none());
    let mut rows = list().rows;
    rows.remove(4);
    pending(&mut b).send(ResultEvent::Rows(Ok(rows))).unwrap();
    b.poll();
    assert_eq!(b.trail.last().unwrap().1, 0);
}

#[test]
fn password_edit_ignores_queued_and_late_scan_results() {
    let mut b = list();
    b.trail.last_mut().unwrap().1 = 4;
    let tx = pending(&mut b);
    for digit in 5..=7 {
        b.graphical_key(Key::Digit(digit)).unwrap();
        assert!(matches!(b.dialog, Dialog::List));
        assert!(b.network.pending.is_some());
    }
    let mut rows = list().rows;
    rows.swap(4, 5);
    tx.send(ResultEvent::Rows(Ok(rows))).unwrap();
    b.graphical_key(Key::Enter).unwrap();
    assert!(tx.send(ResultEvent::Rows(Ok(vec![]))).is_err());
    for n in 5..=7 {
        b.poll();
        b.graphical_key(Key::Digit(n)).unwrap();
        assert!(b.network.pending.is_none());
    }
    let screen = b.screen();
    assert_eq!(screen.keys, ["Enter", "", "", "", "Esc"]);
    let Contents::Message(message) = &screen.contents else {
        panic!()
    };
    assert!(message.contains("Guest · wlan0") && message.ends_with("***▏"));
    assert!(!message.contains("567"));
    let Dialog::Edit {
        operation: Operation::Wifi { iface, ssid },
        text,
        secret: true,
        ..
    } = &b.dialog
    else {
        panic!()
    };
    assert_eq!(
        (iface.as_str(), ssid.as_str(), text.as_str()),
        ("wlan0", "Guest", "567")
    );
}

#[test]
fn connection_keys_skip_captions_and_confirm_the_original_activation() {
    let mut b = list();
    b.graphical_key(Key::Down).unwrap();
    assert_eq!(b.trail.last().unwrap().1, 2);
    for locale in Locale::ALL {
        b.locale = locale;
        let view = b.screen();
        assert_eq!(view.captions, [1, 3]);
        assert!(view
            .keys
            .iter()
            .all(|s| !s.is_empty() && s.chars().count() <= 7));
    }
    let tx = pending(&mut b);
    b.graphical_key(Key::Digit(5)).unwrap();
    assert!(tx.send(ResultEvent::Rows(Ok(vec![]))).is_err());
    assert!(
        matches!(&b.dialog,Dialog::Confirm{operation:Operation::Disconnect{active_path},..} if active_path=="/active/42")
    );
    b.graphical_key(Key::Escape).unwrap();
    assert!(b.network_list());
}

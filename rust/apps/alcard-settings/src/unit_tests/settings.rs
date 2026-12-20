use super::*;
use ratatui::{backend::TestBackend, Terminal};
#[test]
fn all_sections_and_navigation_fit_the_device_in_every_language() {
    for locale in Locale::ALL {
        let mut app = Browser::new();
        app.locale = locale;
        let mut tty = Terminal::new(TestBackend::new(40, 21)).unwrap();
        tty.draw(|frame| app.render(frame)).unwrap();
        let screen = tty.backend().buffer();
        let line = |y| (0..40).map(|x| screen[(x, y)].symbol()).collect::<String>();
        assert_eq!(
            app.rows.len(),
            8 + usize::from(std::path::Path::new("/usr/bin/flatpak").is_file())
        );
        for (i, row) in app.rows.iter().enumerate() {
            assert!(line(i as u16 + 1).contains(tr(locale, row.key)));
        }
        assert!(line(20).contains(tr(locale, "s.nav")));
    }
}
#[test]
fn password_is_masked_on_every_frame() {
    let mut app = Browser::new();
    app.dialog = Dialog::Edit {
        prompt: "Wi-Fi".into(),
        operation: Operation::Wifi {
            iface: "wlan0".into(),
            ssid: "fixture".into(),
        },
        text: Zeroizing::new("only-fixture".into()),
        secret: true,
    };
    let mut tty = Terminal::new(TestBackend::new(40, 21)).unwrap();
    tty.draw(|f| app.render(f)).unwrap();
    let buffer = tty.backend().buffer();
    let screen: String = buffer.content().iter().map(|c| c.symbol()).collect();
    assert!(screen.contains("••••••••••••"));
    assert!(!screen.contains("only-fixture"));
}

#[test]
fn a_long_ipv4_value_remains_visible_on_the_device() {
    let mut app = Browser::new();
    app.rows = vec![Row {
        key: "s.address",
        value: "192.168.100.100/24".into(),
        action: Action::Read,
    }];
    let mut tty = Terminal::new(TestBackend::new(40, 21)).unwrap();
    tty.draw(|frame| app.render(frame)).unwrap();
    let buffer = tty.backend().buffer();
    let status: String = (0..40).map(|x| buffer[(x, 17)].symbol()).collect();
    assert!(status.contains("192.168.100.100/24"));
}

#[test]
fn update_progress_remains_visible_while_the_worker_is_running() {
    let mut browser = Browser::new();
    browser.trail.push((Page::Updates, 0));
    browser.updating = true;
    let (tx, rx) = mpsc::channel();
    browser.job = Some(rx);
    tx.send(ResultEvent::Progress("2.5 MiB".into(), Some(42)))
        .unwrap();
    browser.poll();
    let mut tty = Terminal::new(TestBackend::new(40, 21)).unwrap();
    tty.draw(|f| browser.render(f)).unwrap();
    let buffer = tty.backend().buffer();
    let screen: String = buffer.content().iter().map(|c| c.symbol()).collect();
    assert!(screen.contains("2.5 MiB") && screen.contains("42%"));
    assert!(update_bar(40, None).is_empty());
    assert!(browser.job.is_some());
}

#[test]
fn inline_permissions_keep_a_long_name_and_its_value_visible_in_40_columns() {
    use settings::access::{Control, Edit};
    let r = Row {
        key: "",
        value: "org.example.a.very.long.session.service".into(),
        action: Action::Inline(Control {
            edit: Edit::Decision {
                app: "org.example.App".into(),
                table: "test".into(),
                id: "test".into(),
            },
            current: "talk".into(),
            options: &["none", "see", "talk", "own"],
            origin: "ac.personal",
            detail: "org.example.a.very.long.session.service".into(),
            reset: true,
            text: false,
        }),
    };
    for lang in Locale::ALL {
        let text = access_label(lang, &r, 1, 38);
        assert_eq!(ratatui::text::Line::from(text.as_str()).width(), 38);
        assert!(text.contains("org.example") && text.ends_with(tr(lang, "ac.talk")));
    }
}

#[test]
fn settings_uses_the_same_focus_marker_and_row_fill_as_hello() {
    let browser = Browser::new();
    let mut tty = Terminal::new(TestBackend::new(40, 21)).unwrap();
    tty.draw(|f| browser.render(f)).unwrap();
    let buf = tty.backend().buffer();
    assert_eq!(buf[(0, 1)].symbol(), "▌");
    assert_eq!(
        buf[(0, 1)].fg,
        browser.appearance.marker().style.fg.unwrap()
    );
    assert_eq!(buf[(39, 1)].bg, browser.appearance.focus().bg.unwrap());
}

#[test]
fn graphical_password_entry_hides_input_and_retains_literal_hotkeys() {
    use alcard_input::Key;
    let mut browser = Browser::new();
    browser.locale = Locale::Ru;
    browser.trail.push((Page::Network, 0));
    browser.rows = vec![Row {
        key: "",
        value: "example · 80% WPA2".into(),
        action: Action::Password(Operation::Wifi {
            iface: "wlan0".into(),
            ssid: "example".into(),
        }),
    }];
    browser.graphical_key(Key::Enter).unwrap();
    assert!(browser.editing());
    let screen = browser.screen();
    let prompt = screen.path.last().unwrap();
    assert_eq!(prompt, "Пароль Wi-Fi");
    assert!(matches!(screen.contents, Contents::Message(ref msg) if msg == "example · wlan0\n\n▏"));
    assert_eq!(screen.keys, ["Enter", "", "", "", "Esc"]);
    for ch in "4fx 578".chars() {
        browser.graphical_key(Key::Text(ch)).unwrap();
    }
    assert!(
        matches!(browser.screen().contents, Contents::Message(ref msg) if msg == "example · wlan0\n\n*******▏")
    );
    browser.graphical_key(Key::Escape).unwrap();
    assert!(!browser.editing());
    assert!(matches!(browser.screen().contents, Contents::Rows { .. }));
}

#[test]
fn graphical_navigation_shows_only_the_visited_pages_and_current_field() {
    let mut browser = Browser::new();
    browser.locale = Locale::Ru;
    assert!(browser.screen().path.is_empty());
    browser.trail.push((Page::System, 0));
    browser.trail.push((Page::Updates, 0));
    assert_eq!(browser.screen().path, ["Система", "Обновление системы"]);
    browser.trail.truncate(1);
    browser.trail.push((Page::Language, 0));
    browser.rows.clear();
    browser.dialog = Dialog::Choose {
        prompt: "Язык системы".into(),
        operation: Operation::System("language"),
        values: vec!["ru".into(), "en".into()],
        index: 0,
    };
    assert_eq!(browser.screen().path, ["Язык и клавиатура", "Язык системы"]);
}

#[test]
fn timezone_filter_uses_fourth_slot_and_keeps_editor_keys_literal() {
    use alcard_input::{Key, PadButton};
    let mut browser = Browser::new();
    browser.dialog = Dialog::Zones(Zones::new(
        vec!["Etc/UTC".into(), "Asia/Kathmandu".into()],
        "Etc/UTC",
    ));
    for key in [Key::Digit(7), Key::Tab, Key::Pad(PadButton::Y)] {
        browser.graphical_key(key).unwrap();
        assert_eq!(browser.screen().keys, ["Enter", "", "", "", "Esc"]);
        for key in [
            Key::Digit(7),
            Key::Text('f'),
            Key::Tab,
            Key::Pad(PadButton::Y),
            Key::CtrlC,
        ] {
            assert!(!browser.graphical_key(key).unwrap());
        }
        assert_eq!(browser.screen().input.as_deref(), Some("7f"));
        browser.graphical_key(Key::Escape).unwrap();
        assert!(matches!(&browser.dialog, Dialog::Zones(z) if z.name() == Some("Etc/UTC")));
    }
    browser.graphical_key(Key::Tab).unwrap();
    for c in "+05:45".chars() {
        browser.graphical_key(Key::Text(c)).unwrap();
    }
    assert!(
        matches!(browser.screen().contents, Contents::Rows { labels, .. } if labels == ["(UTC+05:45) Asia/Kathmandu"])
    );
    browser.graphical_key(Key::Text('x')).unwrap();
    assert!(
        matches!(browser.screen().contents, Contents::Rows { labels, .. } if labels.is_empty())
    );
    browser.graphical_key(Key::Backspace).unwrap();
    assert!(
        matches!(browser.screen().contents, Contents::Rows { labels, .. } if labels.len() == 1)
    );
    browser.graphical_key(Key::Enter).unwrap();
    assert!(
        matches!(&browser.dialog, Dialog::Zones(z) if z.name() == Some("Asia/Kathmandu")
        && z.labels().next() == Some("(UTC+05:45) Asia/Kathmandu"))
    );
    browser.graphical_key(Key::Tab).unwrap();
    browser.graphical_key(Key::Text('q')).unwrap();
    browser.graphical_key(Key::Enter).unwrap();
    for k in [Key::Up, Key::Down, Key::Enter] {
        browser.graphical_key(k).unwrap();
    }
    assert!(matches!(&browser.dialog, Dialog::Zones(z) if z.name().is_none()));
}

#[test]
fn navigation_skips_captions_in_both_directions() {
    let rows: Vec<_> = [Action::Caption, Action::Read, Action::Caption, Action::Read]
        .into_iter()
        .map(|action| Row {
            key: "s.device",
            value: String::new(),
            action,
        })
        .collect();
    assert_eq!(next_row(&rows, 1, true), 3);
    assert_eq!(next_row(&rows, 3, true), 1);
    assert_eq!(next_row(&rows, 1, false), 3);
}

#[test]
fn bluetooth_display_code_has_no_local_confirmation() {
    let mut browser = Browser::new();
    browser.dialog = Dialog::Pair {
        prompt: pairing::Prompt::Display("123456".into()),
        text: Zeroizing::default(),
        reply: None,
    };
    let screen = browser.screen();
    assert_eq!(screen.keys[0], "");
    assert!(!screen.keys[4].is_empty());
    assert!(matches!(screen.contents, Contents::Message(ref msg) if msg.contains("123456")));
    let mut tty = Terminal::new(TestBackend::new(40, 21)).unwrap();
    tty.draw(|frame| browser.render(frame)).unwrap();
    let line: String = (0..40)
        .map(|x| tty.backend().buffer()[(x, 20)].symbol())
        .collect();
    assert!(line.contains(tr(browser.locale, "s.cancel_nav")));
}

#[test]
fn graphical_home_leaves_the_third_softkey_inactive() {
    use alcard_input::{Key, PadButton};
    let mut browser = Browser::new();
    for locale in Locale::ALL {
        browser.locale = locale;
        browser.status = "status".into();
        let before = browser.screen();
        assert_eq!(before.keys[2], "");
        assert!(!before.keys[0].is_empty() && !before.keys[4].is_empty());
        for key in [Key::Digit(6), Key::Pad(PadButton::Share)] {
            assert!(!browser.graphical_key(key).unwrap());
            assert!(!browser.busy());
            assert!(browser.screen() == before);
        }
    }
}

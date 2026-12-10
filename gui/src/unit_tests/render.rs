// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn progress_on_the_handheld_animates_only_for_unknown_totals() {
    let theme = Theme::graphite();
    let mut image = Pixmap::new(320, 152).unwrap();
    let mut view = Screen {
        path: vec!["Система".into()],
        contents: Contents::Message("Скачиваем обновление…".into()),
        status: String::new(),
        updating: true,
        progress: None,
        captions: vec![],
        input: None,
        keys: [""; 5],
    };
    paint(&mut image, &view, &theme, &mut 0, 0);
    let first = image.data().to_vec();
    paint(&mut image, &view, &theme, &mut 0, 36);
    assert_ne!(image.data(), first);
    view.progress = Some(50);
    paint(&mut image, &view, &theme, &mut 0, 0);
    let half = image.data().to_vec();
    paint(&mut image, &view, &theme, &mut 0, 100);
    assert_eq!(image.data(), half);
    assert_ne!(image.pixel(75, 123), image.pixel(250, 123));
}

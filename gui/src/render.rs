// SPDX-License-Identifier: GPL-3.0-or-later
use alcard_settings::settings::{Contents, Screen};
use alcard_ui::{chrome, font, theme::Theme};
use tiny_skia::Pixmap;

fn lines(text: &str, width: usize) -> Vec<String> {
    text.split('\n')
        .flat_map(|line| {
            let chars: Vec<_> = line.chars().collect();
            if chars.is_empty() {
                vec![String::new()]
            } else {
                chars.chunks(width).map(|c| c.iter().collect()).collect()
            }
        })
        .collect()
}

/// Retain the current page when its translated ancestors exceed the handheld width.
fn breadcrumb(path: &[String], width: usize) -> String {
    for first in 0..path.len() {
        let prefix = if first == 0 { "" } else { ".. / " };
        let visible = format!("{prefix}{}", path[first..].join(" / "));
        if visible.chars().count() <= width {
            return visible;
        }
    }
    path.last()
        .into_iter()
        .flat_map(|name| name.chars())
        .take(width)
        .collect()
}

pub fn paint(image: &mut Pixmap, view: &Screen, theme: &Theme, scroll: &mut usize) {
    let width = image.width() as i32;
    let height = image.height() as i32;
    image.fill(chrome::rgb(theme.background));
    let top = if view.path.is_empty() {
        2
    } else {
        chrome::bar(image, (0, 0, width, 18), theme);
        let label = breadcrumb(&view.path, 38);
        font::text(image, 8, 5, &label, theme.text, 38);
        20
    };
    let footer = height - 16;
    let status = lines(&view.status, 38);
    let status_rows = if view.status.is_empty() {
        0
    } else {
        status.len().min(2)
    };
    let bottom = footer - 2 - status_rows as i32 * 10;
    match &view.contents {
        Contents::Rows { labels, selected } => {
            let visible = ((bottom - top) / 16).max(1) as usize;
            let start = selected.saturating_add(1).saturating_sub(visible);
            for (i, label) in labels.iter().enumerate().skip(start).take(visible) {
                let y = top + 16 * (i - start) as i32;
                if i == *selected {
                    chrome::selection(image, (3, y, width - 6, 15), theme);
                }
                font::text(image, 9, y + 3, label, theme.text, 38);
            }
        }
        Contents::Message(message) => {
            let rows = lines(message, 36);
            let visible = ((bottom - top - 7) / 11).max(1) as usize;
            *scroll = (*scroll).min(rows.len().saturating_sub(visible));
            chrome::panel(
                image,
                (3, top, width - 6, bottom - top - 1),
                theme.surface,
                theme.border,
            );
            for (i, line) in rows.iter().skip(*scroll).take(visible).enumerate() {
                font::text(image, 12, top + 6 + i as i32 * 11, line, theme.text, 36);
            }
            if let Some(percent) = view.progress {
                chrome::rounded(image, (8, bottom - 7, width - 16, 4), 2, theme.border);
                chrome::rounded(
                    image,
                    (
                        8,
                        bottom - 7,
                        (width - 16) * i32::from(percent.min(100)) / 100,
                        4,
                    ),
                    2,
                    theme.accent,
                );
            }
        }
    }
    for (i, line) in status.iter().take(status_rows).enumerate() {
        font::text(image, 7, bottom + 2 + i as i32 * 10, line, theme.muted, 38);
    }
    chrome::bar(image, (0, footer, width, 16), theme);
    for (i, label) in view.keys.iter().enumerate() {
        font::centered(image, 32 + i as i32 * 64, footer + 4, label, theme.text, 7);
    }
}

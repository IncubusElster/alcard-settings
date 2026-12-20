// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use alcard_input::Key;
use alcard_settings_core::theme::Theme;

#[derive(PartialEq)]
pub enum Contents {
    Rows {
        labels: Vec<String>,
        selected: usize,
    },
    Message(String),
}

#[derive(PartialEq)]
pub struct Screen {
    pub path: Vec<String>,
    pub contents: Contents,
    pub status: String,
    pub updating: bool,
    pub progress: Option<u16>,
    pub captions: Vec<usize>,
    pub input: Option<String>,
    pub keys: [&'static str; 5],
}

impl Browser {
    pub fn window_title(&self) -> &'static str {
        self.locale.text("Settings", "Настройки", "Ajustes")
    }

    pub fn theme(&self) -> &Theme {
        &self.appearance.theme
    }
    pub fn refresh_theme(&mut self) -> bool {
        self.appearance.refresh()
    }
    pub fn busy(&self) -> bool {
        self.job.is_some() || self.pairing.is_some()
    }
    pub fn graphical_key(&mut self, key: Key) -> io::Result<bool> {
        self.handle(self.input_intent(key), None)
    }
    pub fn horizontal(&mut self, forward: bool) -> io::Result<()> {
        if matches!(
            self.trail.last(),
            Some((Page::Access(..) | Page::Sound | Page::Power, _))
        ) && matches!(self.dialog, Dialog::List)
        {
            self.adjust(forward, None)?;
        }
        Ok(())
    }
    pub fn screen(&self) -> Screen {
        let l = self.locale;
        let t = |k| tr(l, k);
        let (page, selected) = self.trail.last().unwrap();
        let mut path: Vec<String> = self
            .trail
            .iter()
            .skip(1)
            .map(|(page, _)| match page {
                Page::Access(install, _) => format!("{} · {}", t(page.title()), install.app_id()),
                _ => t(page.title()).into(),
            })
            .collect();
        let field = |prompt: &str| {
            self.rows
                .get(*selected)
                .filter(|row| !row.key.is_empty())
                .map_or_else(|| prompt.to_owned(), |row| t(row.key).to_owned())
        };
        let back = l.text("Back", "Назад", "Atrás");
        let mut keys = ["", "", "", "", back];
        let mut status = self.status.clone();
        let mut captions = Vec::new();
        let mut input = None;
        let contents = if self.updating {
            keys[4] = if self.cancel_job.is_some() {
                l.text("Cancel", "Отмена", "Anular")
            } else {
                ""
            };
            Contents::Message(std::mem::take(&mut status))
        } else {
            match &self.dialog {
                Dialog::List => {
                    captions = self
                        .rows
                        .iter()
                        .enumerate()
                        .filter_map(|(i, r)| matches!(r.action, Action::Caption).then_some(i))
                        .collect();
                    if !self.busy() {
                        if self.rows.get(*selected).is_some_and(|r| {
                            !matches!(r.action, Action::Caption | Action::Adjust(..))
                        }) {
                            keys[0] = l.text("Open", "Открыть", "Abrir");
                        }
                        if let Some(row) = self.rows.get(*selected) {
                            if *page == Page::Network {
                                match row.action {
                                    Action::Connected { .. } => {
                                        keys[0] = l.text("Profile", "Профиль", "Perfil");
                                        keys[1] = l.text("Disconn", "Откл.", "Desc.");
                                        keys[2] = l.text("Menu", "Меню", "Menú");
                                        keys[3] = l.text("Info", "Инфо", "Info");
                                    }
                                    Action::Password(_) | Action::Confirm(..) => {
                                        keys[0] = l.text("Connect", "Подкл.", "Conect.")
                                    }
                                    Action::Apply(Operation::Radio, _) => {
                                        keys[0] = l.text("Toggle", "Перекл.", "Cambiar")
                                    }
                                    _ => {}
                                }
                            }
                            if let Action::Inline(control) = &row.action {
                                keys[1] = l.text("Edit", "Правка", "Editar");
                                if control.reset {
                                    keys[3] = l.text("Reset", "Сброс", "Reinic");
                                }
                            }
                        }
                    } else {
                        status = t("s.wait").into();
                    }
                    Contents::Rows {
                        labels: self
                            .rows
                            .iter()
                            .map(|row| match (&row.action, page) {
                                (Action::Adjust(control, level), _) => {
                                    adjustment::label(l, row.key, *control, *level, 38)
                                }
                                (_, Page::Access(_, mask)) => access_label(l, row, *mask, 38),
                                _ => label(l, row),
                            })
                            .collect(),
                        selected: *selected,
                    }
                }
                Dialog::Ready => {
                    keys[0] = l.text("Reboot", "Сейчас", "Reinic");
                    keys[4] = l.text("Later", "Позже", "Luego");
                    status.clear();
                    Contents::Message(t("s.os_ready").into())
                }
                Dialog::Zones(zones) => {
                    path.push(t("s.timezone").into());
                    status = if zones.name().is_none() {
                        t("s.none").into()
                    } else {
                        zones.query().to_owned()
                    };
                    if zones.editing() {
                        input = Some(zones.query().to_owned());
                        status.clear();
                        keys = ["Enter", "", "", "", "Esc"];
                    } else {
                        keys[0] = if zones.name().is_some() {
                            l.text("Select", "Выбор", "Elegir")
                        } else {
                            ""
                        };
                        keys[3] = t("s.filter");
                    }
                    Contents::Rows {
                        labels: zones.labels().map(str::to_owned).collect(),
                        selected: zones.index(),
                    }
                }
                Dialog::Choose {
                    prompt,
                    values,
                    index,
                    ..
                } => {
                    path.push(field(prompt));
                    keys[0] = l.text("Select", "Выбор", "Elegir");
                    Contents::Rows {
                        labels: values.iter().map(|v| value(l, v)).collect(),
                        selected: *index,
                    }
                }
                Dialog::Edit {
                    prompt,
                    text,
                    secret,
                    operation,
                } => {
                    keys = ["Enter", "", "", "", "Esc"];
                    let message = if let Operation::Wifi { iface, ssid } = operation {
                        // Long SSIDs must remain distinguishable on the 38-column display.
                        path.push(t("s.password").into());
                        format!(
                            "{} · {}\n\n{}",
                            clean(ssid),
                            clean(iface),
                            "*".repeat(text.chars().count())
                        )
                    } else {
                        path.push(field(prompt));
                        if *secret {
                            "*".repeat(text.chars().count())
                        } else {
                            text.to_string()
                        }
                    };
                    Contents::Message(format!("{message}▏"))
                }
                Dialog::Confirm { prompt, .. } => {
                    path.push(t("s.confirm").into());
                    keys[0] = "OK";
                    Contents::Message(prompt.clone())
                }
                Dialog::Detail(message) => Contents::Message(message.clone()),
                Dialog::Pair { prompt, text, .. } => {
                    let msg = match prompt {
                        pairing::Prompt::Confirm(code) => {
                            keys[0] = "OK";
                            format!("{}\n{}", t("s.btconfirm"), clean(code))
                        }
                        pairing::Prompt::Display(code) => {
                            format!("{}\n{}", t("s.btshow"), clean(code))
                        }
                        pairing::Prompt::Pin | pairing::Prompt::Passkey => {
                            keys = ["Enter", "", "", "", "Esc"];
                            format!("{}\n{}▏", t("s.btpin"), "*".repeat(text.chars().count()))
                        }
                    };
                    Contents::Message(msg)
                }
            }
        };
        Screen {
            path,
            contents,
            status,
            updating: self.updating,
            captions,
            input,
            progress: self.update_percent.filter(|_| self.updating),
            keys,
        }
    }
}

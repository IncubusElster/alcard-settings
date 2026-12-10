// SPDX-License-Identifier: GPL-3.0-or-later
use alcard_input::{Key, PadButton};
use sdl2::{
    controller::{Button, GameController},
    event::Event,
    EventPump, GameControllerSubsystem,
};
use std::collections::HashMap;

pub struct Gamepads {
    controllers: HashMap<u32, GameController>,
    subsystem: GameControllerSubsystem,
    events: EventPump,
}

impl Gamepads {
    pub fn new() -> Option<Self> {
        // Wayland owns the application window. The caller checks its actual keyboard focus.
        sdl2::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
        let sdl = sdl2::init().ok()?;
        Some(Self {
            subsystem: sdl.game_controller().ok()?,
            events: sdl.event_pump().ok()?,
            controllers: HashMap::new(),
        })
    }
    pub fn connected(&self) -> bool {
        !self.controllers.is_empty()
    }

    pub fn poll(&mut self) -> Vec<Key> {
        let mut keys = Vec::new();
        for event in self.events.poll_iter() {
            match event {
                Event::ControllerDeviceAdded { which, .. } => {
                    if let Ok(controller) = self.subsystem.open(which) {
                        self.controllers
                            .insert(controller.instance_id(), controller);
                    }
                }
                Event::ControllerDeviceRemoved { which, .. } => {
                    self.controllers.remove(&which);
                }
                Event::ControllerButtonDown { button, .. } => {
                    let key = match button {
                        Button::Y => Key::Pad(PadButton::Y),
                        Button::A => Key::Pad(PadButton::A),
                        Button::B => Key::Pad(PadButton::B),
                        Button::X => Key::Pad(PadButton::X),
                        Button::Back => Key::Pad(PadButton::Share),
                        Button::DPadUp => Key::Up,
                        Button::DPadDown => Key::Down,
                        _ => continue,
                    };
                    keys.push(key);
                }
                _ => {}
            }
        }
        keys
    }
}

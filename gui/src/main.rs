// SPDX-License-Identifier: GPL-3.0-or-later
use alcard_ui::gamepad::{Gamepads, Input};
mod render;
use alcard_input::Key;
use alcard_settings::settings::{Browser, Contents, Screen};
use alcard_ui::shm::Buffers;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData},
    delegate_dispatch2, delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::{calloop::EventLoop, calloop_wayland_source::WaylandSource},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
        Capability, SeatHandler, SeatState,
    },
    shell::{
        xdg::{
            window::{Window, WindowConfigure, WindowDecorations, WindowHandler},
            XdgShell,
        },
        WaylandSurface,
    },
    shm::{Shm, ShmHandler},
};
use std::{error::Error, time::Duration};
use tiny_skia::Pixmap;
use wayland_client::{
    globals::registry_queue_init,
    protocol::{
        wl_keyboard::WlKeyboard,
        wl_output::{self, WlOutput},
        wl_seat::WlSeat,
        wl_surface::WlSurface,
    },
    Connection, Proxy, QueueHandle,
};

struct Runtime {
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    shm: Shm,
    window: Window,
    buffers: Buffers,
    keyboard: Option<(WlSeat, WlKeyboard)>,
    focused: bool,
    modifiers: Modifiers,
    size: (u32, u32),
    scale: i32,
    configured: bool,
    pending: bool,
    browser: Browser,
    view: Screen,
    dirty: bool,
    exit: bool,
    scroll: usize,
}
fn main() -> Result<(), Box<dyn Error>> {
    let conn = Connection::connect_to_env()?;
    let (globals, queue) = registry_queue_init::<Runtime>(&conn)?;
    let qh = queue.handle();
    let mut events = EventLoop::try_new()?;
    WaylandSource::new(conn.clone(), queue).insert(events.handle())?;
    let compositor = CompositorState::bind(&globals, &qh)?;
    let shell = XdgShell::bind(&globals, &qh)?;
    let window = shell.create_window(
        compositor.create_surface(&qh),
        WindowDecorations::RequestServer,
        &qh,
    );
    window.set_app_id("alcard-settings");
    let browser = Browser::new();
    let view = browser.screen();
    window.set_title(browser.window_title());
    window.set_maximized();
    window.commit();
    let shm = Shm::bind(&globals, &qh)?;
    let buffers = Buffers::new(&shm)?;
    let mut state = Runtime {
        registry: RegistryState::new(&globals),
        seats: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        shm,
        window,
        buffers,
        keyboard: None,
        focused: false,
        modifiers: Modifiers::default(),
        size: (320, 152),
        scale: 1,
        configured: false,
        pending: false,
        browser,
        view,
        dirty: true,
        exit: false,
        scroll: 0,
    };
    let mut image = Pixmap::new(320, 152).unwrap();
    let mut pads = Gamepads::new();
    let clock = std::time::Instant::now();
    while !state.exit {
        let timeout = if state.view.updating
            || state.browser.adjusting()
            || (state.focused && pads.as_ref().is_some_and(Gamepads::connected))
        {
            50
        } else if state.browser.busy() {
            100
        } else {
            500
        };
        events.dispatch(Duration::from_millis(timeout), &mut state)?;
        if let Some(pads) = &mut pads {
            for key in pads.poll() {
                if state.focused {
                    match key {
                        Input::Soft(button) => state.input(Key::Pad(button)),
                        Input::Up => state.input(Key::Up),
                        Input::Down => state.input(Key::Down),
                        Input::Left | Input::Right => state.horizontal(key == Input::Right),
                    }
                }
            }
        }
        state.browser.poll();
        state.exit |= state.browser.flush_adjustments(None)?;
        state.dirty |= state.browser.refresh_theme();
        let view = state.browser.screen();
        if state.view != view {
            state.scroll = 0;
            state.view = view;
            state.dirty = true;
        }
        state.dirty |= state.view.updating && state.view.progress.is_none();
        if state.configured && !state.pending && state.dirty {
            render::paint(
                &mut image,
                &state.view,
                state.browser.theme(),
                &mut state.scroll,
                (clock.elapsed().as_millis() / 20) as u64,
            );
            let surface = state.window.wl_surface();
            if state
                .buffers
                .attach(&image, surface, state.size, state.scale)?
            {
                if surface.version() >= 3 {
                    surface.set_buffer_scale(state.scale);
                }
                surface.damage(0, 0, i32::MAX, i32::MAX);
                surface.frame(&qh, FrameCallbackData(surface.clone()));
                surface.commit();
                state.pending = true;
                state.dirty = false;
            }
        }
    }
    Ok(())
}
impl CompositorHandler for Runtime {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        scale: i32,
    ) {
        self.scale = scale.max(1);
        self.dirty = true;
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: wl_output::Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: u32) {
        self.pending = false;
    }
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &WlOutput,
    ) {
    }
}
impl WindowHandler for Runtime {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) {
        self.input(Key::CtrlC);
    }
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &Window,
        c: WindowConfigure,
        _: u32,
    ) {
        self.size = (
            c.new_size.0.map_or(320, |n| n.get()),
            c.new_size.1.map_or(152, |n| n.get()),
        );
        self.configured = true;
        self.dirty = true;
    }
}
impl OutputHandler for Runtime {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
}
impl SeatHandler for Runtime {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
    fn new_capability(&mut self, _: &Connection, q: &QueueHandle<Self>, s: WlSeat, c: Capability) {
        if c == Capability::Keyboard && self.keyboard.is_none() {
            if let Ok(k) = self.seats.get_keyboard(q, &s, None) {
                self.keyboard = Some((s, k));
            }
        }
    }
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        s: WlSeat,
        c: Capability,
    ) {
        if c == Capability::Keyboard && self.keyboard.as_ref().is_some_and(|(seat, _)| seat == &s) {
            let (_, k) = self.keyboard.take().unwrap();
            if k.version() >= 3 {
                k.release();
            }
            self.focused = false;
        }
    }
    fn remove_seat(&mut self, c: &Connection, q: &QueueHandle<Self>, s: WlSeat) {
        self.remove_capability(c, q, s, Capability::Keyboard);
    }
}
impl KeyboardHandler for Runtime {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        s: &WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        self.focused = s == self.window.wl_surface();
    }
    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: &WlSurface,
        _: u32,
    ) {
        self.focused = false;
    }
    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        e: KeyEvent,
    ) {
        if !self.focused || self.modifiers.alt || self.modifiers.logo {
            return;
        }
        if self.modifiers.ctrl {
            if matches!(e.keysym, Keysym::c | Keysym::C) {
                self.input(Key::CtrlC);
            }
            return;
        }
        let editing = self.browser.editing();
        if !editing {
            let direction = match (e.raw_code, e.keysym) {
                (33, _) | (_, Keysym::Up) => Some(Key::Up),
                (45, _) | (_, Keysym::Down) => Some(Key::Down),
                _ => None,
            };
            if let Some(key) = direction {
                if matches!(self.view.contents, Contents::Message(_)) {
                    self.scroll = if key == Key::Up {
                        self.scroll.saturating_sub(1)
                    } else {
                        self.scroll.saturating_add(1)
                    };
                    self.dirty = true;
                } else {
                    self.input(key);
                }
                return;
            }
            if matches!(e.raw_code, 44 | 46) || matches!(e.keysym, Keysym::Left | Keysym::Right) {
                self.horizontal(e.raw_code == 46 || e.keysym == Keysym::Right);
                return;
            }
        }
        let key = match e.keysym {
            Keysym::Return | Keysym::KP_Enter => Key::Enter,
            Keysym::Escape => Key::Escape,
            Keysym::BackSpace => Key::Backspace,
            Keysym::Tab if self.browser.choosing_zone() || self.browser.network_list() => Key::Tab,
            Keysym::F2 if !editing => Key::Digit(6),
            Keysym::F3 if !editing => Key::Digit(7),
            Keysym::space => Key::Space,
            _ if !editing && (5..=9).contains(&e.raw_code) => Key::Digit((e.raw_code - 1) as u8),
            _ => {
                if let Some(text) = e.utf8 {
                    for c in text.chars().filter(|c| !c.is_control()) {
                        self.input(Key::Text(c));
                    }
                }
                return;
            }
        };
        self.input(key);
    }
    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        modifiers: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.modifiers = modifiers;
    }
}
impl ShmHandler for Runtime {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}
impl ProvidesRegistryState for Runtime {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}
delegate_dispatch2!(Runtime);
delegate_registry!(Runtime);

impl Runtime {
    fn horizontal(&mut self, forward: bool) {
        if let Err(e) = self.browser.horizontal(forward) {
            eprintln!("Settings: {e}");
        }
    }

    fn input(&mut self, key: Key) {
        match self.browser.graphical_key(key) {
            Ok(exit) => self.exit = exit,
            Err(e) => eprintln!("Settings: {e}"),
        }
    }
}

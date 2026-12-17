use crate::lang::tr;
use crate::{
    BUS, catalog,
    clipboard::Clipboard,
    shortcut::{self, Conflict, Shortcut},
    store::{self, Capture, Entry, Info, Settings, Store},
};
use anyhow::Result;
use cosmic::iced::{
    self, Event, Point, Size, Subscription, Task,
    event::{
        PlatformSpecific,
        wayland::{self, OutputEvent},
    },
    keyboard::{self, Key, key::Named},
    mouse,
    platform_specific::{
        runtime::wayland::layer_surface::{IcedOutput, SctkLayerSurfaceSettings},
        shell::wayland::commands::layer_surface::*,
    },
    widget::{image::Handle, operation},
    window,
};
use cosmic_settings_config::shortcuts::Binding;
use std::{collections::HashMap, sync::Arc, time::Duration};
use wayland_client::protocol::wl_output::WlOutput;

pub const WIDTH: f32 = 480.;
pub const HEIGHT: f32 = 520.;
#[derive(Clone, Debug)]
pub enum Msg {
    Command(String),
    Captured(Arc<Capture>),
    Import,
    Portal(crate::portal::Status),
    ConfigurePortal,
    Appearance(crate::appearance::System),
    OpenRepository(&'static str),
    Error(String),
    Prune,
    Input(window::Id, Box<Event>),
    Close,
    Back,
    Tab(usize),
    Menu(i64),
    Dismiss,
    Pin(i64),
    Remove(i64),
    Use(i64),
    Details(i64),
    Settings,
    Confirm,
    Clear,
    Query(String),
    Group(usize),
    Palette(usize),
    Tone(usize),
    Pick(usize),
    More,
    Scrolled(f32),
    Set(Setting),
    Record,
    DefaultKey,
    ConfirmKey,
    CancelKey,
    Unbind,
    SendBatch,
    CancelBatch,
}
#[derive(Clone, Copy, Debug)]
pub enum Setting {
    Language(crate::lang::Language),
    Private,
    Passwords,
    Images,
    Paste,
    Limit(i32),
    Days(u32),
    Opacity(u8),
    Theme(crate::appearance::Mode),
    SystemColor(bool),
    ColorValue([u8; 3]),
    Channel(usize, u8),
}
#[derive(PartialEq, Debug, Clone, Copy)]
pub enum Page {
    Main,
    Settings,
    Details(i64),
    Clear,
}
pub struct Hub {
    pub db: Store,
    pub theme: iced::Theme,
    pub system: crate::appearance::System,
    refresh_theme: async_channel::Sender<()>,
    pub clip: Clipboard,
    pub rows: Vec<Entry>,
    pub thumbs: HashMap<i64, Handle>,
    pub detail: Option<(Info, Option<Handle>)>,
    pub page: Page,
    pub palette: Option<usize>,
    pub menu: Option<i64>,
    pub menu_y: f32,
    pub tab: usize,
    pub group: [usize; 4],
    pub query: String,
    pub values: Vec<String>,
    pub shown: usize,
    pub cursor: usize,
    pub shift: bool,
    pub batch: String,
    pub error: String,
    pub shortcut: Option<Shortcut>,
    pub conflict: Option<Conflict>,
    pub recording: bool,
    pub key_error: String,
    pub portal: Option<async_channel::Sender<()>>,
    pub portal_status: crate::portal::Status,
    minimized: bool,
    pub window: Option<window::Id>,
    pub pos: Point,
    size: Size,
    pointer: Point,
    drag: Option<Point>,
    screen: String,
    outputs: HashMap<String, (WlOutput, Size)>,
    scroll: f32,
}
impl Hub {
    pub fn new(db: Store, clip: Clipboard, tx: async_channel::Sender<Msg>) -> Result<Self> {
        let mut key_error = String::new();
        let shortcut = match Shortcut::new() {
            Ok(mut keys) => {
                // A busy default is harmless. Ask only on an explicit reassignment.
                if keys.current.is_none()
                    && !db.opt.shortcut_disabled
                    && let Err(e) = keys.assign(Some(shortcut::default_key()), None)
                {
                    key_error = e.to_string();
                }
                Some(keys)
            }
            Err(e) => {
                key_error = e.to_string();
                None
            }
        };
        let refresh_theme = crate::appearance::watch(tx.clone());
        let system = crate::appearance::System::default();
        let portal = if shortcut.is_none() && !crate::shortcut::cosmic() {
            key_error.clear();
            Some(crate::portal::start(tx))
        } else {
            None
        };
        Ok(Self {
            system,
            refresh_theme,
            theme: system.theme(&db.opt),
            minimized: false,
            portal,
            portal_status: crate::portal::Status::Checking,
            db,
            clip,
            rows: vec![],
            thumbs: HashMap::new(),
            detail: None,
            page: Page::Main,
            palette: None,
            menu: None,
            menu_y: 0.,
            tab: 0,
            group: [0, 1, 1, 1],
            query: String::new(),
            values: vec![],
            shown: 120,
            cursor: 0,
            shift: false,
            batch: String::new(),
            error: String::new(),
            shortcut,
            conflict: None,
            recording: false,
            key_error,
            window: None,
            pos: Point::ORIGIN,
            size: Size::new(1920., 1080.),
            pointer: Point::ORIGIN,
            drag: None,
            screen: String::new(),
            outputs: HashMap::new(),
            scroll: 0.,
        })
    }
    pub fn subscription(&self) -> Subscription<Msg> {
        Subscription::batch([
            Subscription::run(|| BUS.get().unwrap().clone()),
            iced::time::every(Duration::from_secs(600)).map(|_| Msg::Prune),
            iced::event::listen_with(|e, _, id| match e {
                Event::Keyboard(_)
                | Event::Window(_)
                | Event::Mouse(
                    mouse::Event::CursorMoved { .. }
                    | mouse::Event::ButtonPressed(_)
                    | mouse::Event::ButtonReleased(_),
                )
                | Event::PlatformSpecific(PlatformSpecific::Wayland(
                    wayland::Event::Output(..) | wayland::Event::Layer(..),
                )) => Some(Msg::Input(id, Box::new(e))),
                _ => None,
            }),
        ])
    }
    fn refresh(&mut self) -> Result<()> {
        if self.window.is_none() {
            return Ok(());
        }
        self.rows = self.db.list()?;
        let mut handles = HashMap::new();
        for r in &mut self.rows {
            if let Some(data) = r.thumb.take() {
                handles.insert(
                    r.id,
                    self.thumbs
                        .remove(&r.id)
                        .unwrap_or_else(|| Handle::from_bytes(data)),
                );
            }
        }
        self.thumbs = handles;
        if self.tab == 0 {
            self.cursor = self.cursor.min(self.rows.len().saturating_sub(1));
        }
        Ok(())
    }
    fn set(&mut self, opt: Settings) -> Result<()> {
        let prev = &self.db.opt;
        let recolor =
            prev.theme != opt.theme || self.system.accent(prev) != self.system.accent(&opt);
        self.db.configure(opt.clone())?;
        if recolor {
            self.theme = self.system.theme(&opt);
        }
        *self.clip.opt.lock().unwrap() = opt;
        Ok(())
    }
    fn close(&mut self) -> Task<Msg> {
        self.palette = None;
        self.drag = None;
        self.menu = None;
        self.recording = false;
        self.detail = None;
        self.conflict = None;
        self.shift = false;
        self.batch.clear();
        self.rows.clear();
        self.thumbs.clear();
        self.minimized = false;
        self.window.take().map_or_else(Task::none, |id| {
            if self.clip.layer {
                destroy_layer_surface(id)
            } else {
                window::close(id)
            }
        })
    }
    fn place(&mut self) {
        if !self.clip.layer {
            self.pos = Point::new(
                ((self.size.width - WIDTH) / 2.).max(0.),
                ((self.size.height - HEIGHT) / 2.).max(0.),
            );
            return;
        }
        let [x, y] = self.db.opt.position(&self.screen).unwrap_or([
            ((self.size.width - WIDTH) / 2.) as i32,
            ((self.size.height - HEIGHT) / 2.) as i32,
        ]);
        self.pos = clamp(Point::new(x as f32, y as f32), self.size);
    }
    fn show(&mut self, cmd: String) -> Result<Task<Msg>> {
        if cmd == "--quit" {
            return Ok(iced::exit());
        }
        if cmd == "--daemon" {
            return Ok(Task::none());
        }
        // A minimized xdg_toplevel cannot be unminimized by the client.
        // Recreate it when a new invocation arrives before focus returns.
        if self.minimized {
            let close = self.close();
            return Ok(close.chain(self.show(cmd)?));
        }
        if cmd == "--toggle" && self.window.is_some() {
            return Ok(self.close());
        }
        let _ = self.refresh_theme.try_send(());
        let task = if self.window.is_none() && !self.clip.layer {
            self.size = Size::new(WIDTH, HEIGHT);
            self.place();
            let (id, task) = window::open(window::Settings {
                size: self.size,
                min_size: Some(self.size),
                resizable: false,
                decorations: false,
                transparent: true,
                exit_on_close_request: false,
                ..Default::default()
            });
            self.window = Some(id);
            self.refresh()?;
            task.discard()
        } else if self.window.is_none() {
            let id = window::Id::unique();
            self.window = Some(id);
            self.screen = self.clip.begin_selection();
            if self.screen.is_empty() {
                self.screen = if self.outputs.len() == 1 {
                    self.outputs.keys().next().cloned().unwrap_or_default()
                } else {
                    "default".into()
                };
            }
            let mut output = IcedOutput::Active;
            if let Some((o, size)) = self.outputs.get(&self.screen) {
                self.size = *size;
                output = IcedOutput::Output(o.clone())
            }
            self.place();
            self.refresh()?;
            get_layer_surface(SctkLayerSurfaceSettings {
                id,
                namespace: "fuguhub".into(),
                output,
                layer: Layer::Overlay,
                anchor: Anchor::all(),
                keyboard_interactivity: KeyboardInteractivity::Exclusive,
                exclusive_zone: -1,
                size: Some((None, None)),
                size_limits: iced::Limits::NONE,
                ..Default::default()
            })
        } else {
            Task::none()
        };
        let tab = match cmd.as_str() {
            "--emoji" => 1,
            "--kaomoji" => 2,
            "--symbols" => 3,
            _ => 0,
        };
        let mut focus = self.select(tab);
        if cmd == "--settings" {
            focus = self.handle(Msg::Settings)?
        }
        Ok(Task::batch([task, focus]))
    }
    pub fn cols(&self) -> usize {
        [1, 10, 2, 6][self.tab]
    }
    fn results(&mut self) {
        self.palette = None;
        self.cursor = 0;
        self.scroll = 0.;
        self.shown = if self.tab == 2 { usize::MAX } else { 120 };
        let group = self.group[self.tab];
        self.values = if group == 0 && self.query.trim().is_empty() {
            self.db
                .opt
                .recent
                .get(&self.tab.to_string())
                .cloned()
                .unwrap_or_default()
        } else {
            catalog::find(self.tab, group, &self.query)
        };
    }
    pub fn preferred<'a>(&'a self, v: &'a str) -> &'a str {
        if self.tab == 1 {
            self.db.opt.preferred(v)
        } else {
            v
        }
    }
    fn choose(&mut self, s: &str) -> Result<Task<Msg>> {
        if !self.db.opt.private {
            let mut opt = self.db.opt.clone();
            opt.remember(self.tab, s);
            self.set(opt)?;
        }
        self.batch.push_str(s);
        if self.shift {
            Ok(Task::none())
        } else {
            self.handle(Msg::SendBatch)
        }
    }
    fn select(&mut self, i: usize) -> Task<Msg> {
        self.tab = i;
        self.page = Page::Main;
        self.query.clear();
        self.menu = None;
        self.detail = None;
        self.recording = false;
        self.conflict = None;
        self.results();
        self.reset_scroll()
    }
    fn reset_scroll(&self) -> Task<Msg> {
        let mut tasks = vec![scroll(0.)];
        if self.page == Page::Main && self.tab == 1 {
            tasks.push(operation::focus("query"))
        }
        Task::batch(tasks)
    }
    pub fn update(&mut self, msg: Msg) -> Task<Msg> {
        let before = self.recording;
        let task = match self.handle(msg) {
            Ok(t) => t,
            Err(e) => {
                self.error = e.to_string();
                eprintln!("FuguHub: {e:#}");
                Task::none()
            }
        };
        if before != self.recording {
            let inhibit=iced::platform_specific::shell::wayland::commands::keyboard_shortcuts_inhibit::inhibit_shortcuts(self.recording);
            Task::batch([task, inhibit.discard()])
        } else {
            task
        }
    }
    fn publish(&mut self, parts: Arc<store::Parts>) -> Result<Task<Msg>> {
        if self.clip.monitors() {
            self.clip.publish(parts)?;
            Ok(self.close())
        } else {
            // The input serial is only valid while the window has focus.
            let Some(id) = self.window else {
                return Ok(Task::none());
            };
            self.batch.clear();
            self.shift = false;
            self.menu = None;
            self.minimized = true;
            Ok(
                iced::clipboard::write_data(crate::clipboard::Selection(parts))
                    .chain(window::minimize(id, true)),
            )
        }
    }
    fn handle(&mut self, msg: Msg) -> Result<Task<Msg>> {
        match msg {
            Msg::Appearance(system) => {
                self.system = system;
                self.theme = system.theme(&self.db.opt);
            }
            Msg::Portal(status) => self.portal_status = status,
            Msg::OpenRepository(url) => {
                let mut browser = std::process::Command::new("xdg-open").arg(url).spawn()?;
                std::thread::spawn(move || {
                    let _ = browser.wait();
                });
                return Ok(self.close());
            }
            Msg::ConfigurePortal => {
                if let Some(send) = &self.portal {
                    let _ = send.try_send(());
                    return Ok(self.close());
                }
            }
            Msg::Command(cmd) => return self.show(cmd),
            Msg::Prune => {
                self.db.prune()?;
                self.refresh()?;
            }
            Msg::Import => {
                if !self.db.opt.private && !self.clip.monitors() {
                    return Ok(
                        iced::clipboard::read_data::<crate::clipboard::Import>().map(|value| {
                            match value
                                .and_then(|v| Capture::new(String::new(), v.0, store::now()).ok())
                            {
                                Some(c) => Msg::Captured(Arc::new(c)),
                                None => Msg::Error(
                                    tr(
                                        "Нет доступных данных для импорта",
                                        "No clipboard data to import",
                                    )
                                    .into(),
                                ),
                            }
                        }),
                    );
                }
            }
            Msg::Captured(c) => {
                self.db.save(&c)?;
                self.refresh()?;
            }
            Msg::Error(e) => self.error = e,
            Msg::Input(id, e) => return self.input(id, *e),
            Msg::Tab(i) => return Ok(self.select(i)),
            Msg::Close => return Ok(self.close()),
            Msg::Back => {
                if self.recording || self.conflict.is_some() {
                    self.recording = false;
                    self.key_error.clear();
                    self.conflict = None;
                } else if self.palette.take().is_some() || self.menu.take().is_some() {
                } else if self.page != Page::Main {
                    return Ok(self.select(self.tab));
                } else if !self.batch.is_empty() {
                    self.batch.clear()
                } else if !self.query.is_empty() {
                    self.query.clear();
                    self.results();
                    return Ok(self.reset_scroll());
                } else {
                    return Ok(self.close());
                }
            }
            Msg::Menu(id) => {
                self.menu = Some(id);
                self.menu_y = (self.pointer.y - self.pos.y + 12.).clamp(20., HEIGHT - 130.);
                self.cursor = self.rows.iter().position(|r| r.id == id).unwrap_or(0);
            }
            Msg::Dismiss => {
                self.palette = None;
                self.menu = None;
                self.error.clear()
            }
            Msg::Pin(id) => {
                self.db.pin(id)?;
                self.menu = None;
                self.refresh()?;
            }
            Msg::Remove(id) => {
                self.db.delete(Some(id))?;
                self.menu = None;
                self.refresh()?;
            }
            Msg::Use(id) => {
                let parts = self.db.parts(id)?;
                self.db.used(id)?;
                return self.publish(parts);
            }
            Msg::Details(id) => {
                let data = store::describe(self.db.parts(id)?.as_ref(), false)?;
                let img = data.png.clone().map(Handle::from_bytes);
                self.detail = Some((data, img));
                self.page = Page::Details(id);
                self.menu = None;
                return Ok(scroll(0.));
            }
            Msg::Settings => {
                self.page = Page::Settings;
                if let Some(keys) = &mut self.shortcut {
                    self.key_error = match keys.refresh() {
                        Ok(()) => String::new(),
                        Err(e) => e.to_string(),
                    };
                }
                return Ok(scroll(0.));
            }
            Msg::Confirm => self.page = Page::Clear,
            Msg::Clear => {
                self.db.delete(None)?;
                self.refresh()?;
                return Ok(self.select(0));
            }
            Msg::Query(text) => {
                if self.tab != 1 {
                    return Ok(Task::none());
                }
                self.query = text;
                self.results();
                return Ok(scroll(0.));
            }
            Msg::Group(i) => {
                self.group[self.tab] = i;
                self.query.clear();
                self.results();
                return Ok(self.reset_scroll());
            }
            Msg::More => self.shown += 120,
            Msg::Scrolled(y) => self.scroll = y,
            Msg::Palette(i) => {
                self.palette = Some(i);
                self.menu_y = self.pointer.y - self.pos.y;
            }
            Msg::Tone(j) => {
                if let Some(i) = self.palette.take()
                    && let Some(p) = self.values.get(i).and_then(|v| catalog::palette(v))
                    && let Some(&v) = p.get(j)
                {
                    return self.choose(v);
                }
            }
            Msg::Pick(i) => {
                if let Some(s) = self.values.get(i).map(|v| self.preferred(v).to_owned()) {
                    return self.choose(&s);
                }
            }
            Msg::SendBatch => {
                if !self.batch.is_empty() {
                    let parts = Arc::new(store::plain(&self.batch));
                    return self.publish(parts);
                }
            }
            Msg::CancelBatch => self.batch.clear(),
            Msg::Set(change) => {
                let mut o = self.db.opt.clone();
                match change {
                    Setting::Language(language) => o.language = language,
                    Setting::Private => o.private = !o.private,
                    Setting::Images => o.images = !o.images,
                    Setting::Paste => o.paste = !o.paste,
                    Setting::Passwords => o.passwords = !o.passwords,
                    Setting::Limit(n) => o.limit = o.limit.saturating_add_signed(n).clamp(1, 500),
                    Setting::Days(n) => o.days = n,
                    Setting::Opacity(v) => o.opacity = v,
                    Setting::Theme(mode) => o.theme = mode,
                    Setting::SystemColor(on) => o.system_accent = on,
                    Setting::ColorValue(rgb) => o.custom_color = rgb,
                    Setting::Channel(i, v) => o.custom_color[i] = v,
                }
                self.set(o)?;
                if matches!(
                    change,
                    Setting::Theme(_)
                        | Setting::SystemColor(_)
                        | Setting::ColorValue(_)
                        | Setting::Channel(..)
                        | Setting::Opacity(_)
                ) {
                    return Ok(Task::none());
                }
                if let Setting::Language(language) = change {
                    language.apply();
                    self.recording = false;
                    self.conflict = None;
                    self.error.clear();
                    self.key_error.clear();
                    if self.shortcut.is_none() && self.portal.is_none() {
                        match Shortcut::new() {
                            Ok(keys) => self.shortcut = Some(keys),
                            Err(e) => self.key_error = e.to_string(),
                        }
                    }
                }
                self.refresh()?;
            }
            Msg::Record => {
                self.recording = true;
                self.key_error.clear();
                self.conflict = None
            }
            Msg::DefaultKey => self.bind(Some(shortcut::default_key()), false),
            Msg::Unbind => self.bind(None, false),
            Msg::ConfirmKey => {
                if let Some(c) = &self.conflict {
                    self.bind(Some(c.binding.clone()), true)
                }
            }
            Msg::CancelKey => {
                self.conflict = None;
                self.recording = false;
                self.key_error.clear()
            }
        }
        Ok(Task::none())
    }
    fn bind(&mut self, b: Option<Binding>, confirm: bool) {
        self.recording = false;
        self.key_error.clear();
        let previous = self.conflict.take();
        if let Some(keys) = &mut self.shortcut {
            match keys.assign(b, if confirm { previous.as_ref() } else { None }) {
                Ok(maybe) => {
                    self.conflict = maybe;
                    if self.conflict.is_none() {
                        let mut opt = self.db.opt.clone();
                        opt.shortcut_disabled = keys.current.is_none();
                        if let Err(e) = self.set(opt) {
                            self.key_error = e.to_string()
                        }
                    }
                }
                Err(e) => self.key_error = format!("{e:#}"),
            }
        }
    }
    fn input(&mut self, id: window::Id, e: Event) -> Result<Task<Msg>> {
        if let Event::PlatformSpecific(PlatformSpecific::Wayland(wayland::Event::Output(
            ref event,
            ref out,
        ))) = e
        {
            match event {
                OutputEvent::Created(Some(info)) | OutputEvent::InfoUpdate(info) => {
                    if let (Some(name), Some((w, h))) = (&info.name, info.logical_size) {
                        self.outputs
                            .insert(name.clone(), (out.clone(), Size::new(w as f32, h as f32)));
                    }
                }
                OutputEvent::Removed => self.outputs.retain(|_, (o, _)| o != out),
                _ => {}
            }
        }
        if self.window != Some(id) {
            return Ok(Task::none());
        }
        match e {
            Event::Window(window::Event::Opened { size, .. } | window::Event::Resized(size))
                if size.width > 1. && size.height > 1. =>
            {
                self.size = size;
                if self.drag.is_none() {
                    self.place();
                }
                return Ok(self.reset_scroll());
            }
            Event::Window(window::Event::CloseRequested) => return Ok(self.close()),
            Event::Window(window::Event::Focused) => self.minimized = false,
            Event::Window(window::Event::Closed) => self.window = None,
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                self.pointer = position;
                if let Some(d) = self.drag {
                    self.pos = clamp(Point::new(position.x - d.x, position.y - d.y), self.size)
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = self.pointer - self.pos;
                if (0.0..WIDTH).contains(&p.x) && (0.0..19.).contains(&p.y) && self.menu.is_none() {
                    if !self.clip.layer {
                        return Ok(window::drag(id));
                    }
                    self.drag = Some(Point::new(p.x, p.y))
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if self.drag.take().is_some() =>
            {
                let mut opt = self.db.opt.clone();
                if self.screen == "default"
                    && self.outputs.len() == 1
                    && let Some(name) = self.outputs.keys().next()
                {
                    self.screen = name.clone();
                }
                opt.remember_position(
                    &self.screen,
                    [self.pos.x.round() as i32, self.pos.y.round() as i32],
                );
                self.set(opt)?;
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                let release = self.shift && !m.shift();
                self.shift = m.shift();
                if release && !self.batch.is_empty() {
                    return self.handle(Msg::SendBatch);
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key,

                modifiers,
                repeat,
                ..
            }) => {
                if key == Key::Named(Named::Escape) {
                    return self.handle(Msg::Back);
                }
                if self.palette.is_some() {
                    return Ok(Task::none());
                }
                if self.recording {
                    if !repeat {
                        match shortcut::parse(key, modifiers) {
                            Ok(Some(b)) => self.bind(Some(b), false),
                            Ok(None) => {}
                            Err(e) => self.key_error = e.to_string(),
                        }
                    }
                    return Ok(Task::none());
                }
                if key == Key::Named(Named::Shift) {
                    self.shift = true
                }
                if key == Key::Named(Named::Enter) && !repeat {
                    if let Page::Details(i) = self.page {
                        return self.handle(Msg::Use(i));
                    }
                    if self.page == Page::Main && self.menu.is_none() {
                        if self.tab != 0 {
                            return self.handle(Msg::Pick(self.cursor));
                        }
                        if let Some(r) = self.rows.get(self.cursor) {
                            return self.handle(Msg::Use(r.id));
                        }
                    }
                }
                if self.page == Page::Main {
                    if modifiers.control() && !repeat {
                        if self.tab == 0
                            && let Some(r) = self.rows.get(self.cursor)
                        {
                            if shortcut::letter(&key) == Some('i') {
                                return self.handle(Msg::Details(r.id));
                            }
                            if shortcut::letter(&key) == Some('p') {
                                return self.handle(Msg::Pin(r.id));
                            }
                            if shortcut::letter(&key) == Some('d') {
                                return self.handle(Msg::Remove(r.id));
                            }
                        } else if self.tab == 1 && shortcut::letter(&key) == Some('f') {
                            return Ok(operation::focus("query"));
                        }
                    }
                    if self.menu.is_none()
                        && let Key::Named(n) = key
                    {
                        return Ok(self.navigate(n));
                    }
                }
            }
            Event::Keyboard(keyboard::Event::KeyReleased {
                key: Key::Named(Named::Shift),
                ..
            }) => {
                self.shift = false;
                if !self.batch.is_empty() {
                    return self.handle(Msg::SendBatch);
                }
            }
            _ => {}
        }
        Ok(Task::none())
    }
    fn navigate(&mut self, key: Named) -> Task<Msg> {
        let step = self.cols() as isize;
        let delta = match key {
            Named::ArrowDown => step,
            Named::ArrowUp => -step,
            Named::ArrowLeft if self.query.is_empty() => -1,
            Named::ArrowRight if self.query.is_empty() => 1,
            _ => return Task::none(),
        };
        let count = if self.tab == 0 {
            self.rows.len()
        } else {
            self.values.len()
        };
        self.cursor = self
            .cursor
            .saturating_add_signed(delta)
            .min(count.saturating_sub(1));
        if self.cursor >= self.shown {
            self.shown += 120
        }
        let (top, height) = if self.tab == 0 {
            let y = self
                .rows
                .iter()
                .take(self.cursor)
                .map(|r| if r.kind == "image" { 64. } else { 34. })
                .sum::<f32>();
            (
                y + if self.rows.first().is_some_and(|r| r.pin)
                    && self.rows.get(self.cursor).is_some_and(|r| !r.pin)
                {
                    60.
                } else {
                    30.
                },
                360.,
            )
        } else {
            (
                (self.cursor / self.cols()) as f32 * 42.,
                [0., 330., 220., 260.][self.tab],
            )
        };
        if top < self.scroll {
            scroll(top)
        } else if top + 64. > self.scroll + height {
            scroll(top + 64. - height)
        } else {
            Task::none()
        }
    }
}
pub fn clamp(p: Point, size: Size) -> Point {
    Point::new(
        p.x.clamp(0., (size.width - WIDTH).max(0.)),
        p.y.clamp(0., (size.height - HEIGHT).max(0.)),
    )
}
fn scroll(y: f32) -> Task<Msg> {
    operation::scroll_to(
        "list",
        operation::AbsoluteOffset {
            x: None,
            y: Some(y),
        },
    )
}

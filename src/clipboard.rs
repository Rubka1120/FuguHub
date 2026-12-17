use crate::lang::tr;
use crate::{
    Msg,
    store::{self, Capture, MARK, MAX, Parts, Settings},
};
use anyhow::{Context, Result, ensure};
use cosmic_protocols::toplevel_info::v1::client::{
    zcosmic_toplevel_handle_v1 as top, zcosmic_toplevel_info_v1 as info,
};
use rustix::{
    event::{PollFd, PollFlags, poll},
    pipe::{PipeFlags, pipe_with},
};
use std::{
    collections::HashMap,
    fs::File,
    io::{Read, Seek, Write},
    os::fd::AsFd,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, delegate_noop, event_created_child,
    protocol::{wl_output, wl_registry, wl_seat},
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1 as keys, zwp_virtual_keyboard_v1 as vk,
};
use wayland_protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1 as dev, zwlr_data_control_manager_v1 as mgr,
    zwlr_data_control_offer_v1 as offer, zwlr_data_control_source_v1 as source,
};
use xkbcommon::xkb;

use wayland_protocols::ext::data_control::v1::client::{
    ext_data_control_device_v1 as ext_dev, ext_data_control_manager_v1 as ext_mgr,
    ext_data_control_offer_v1 as ext_offer, ext_data_control_source_v1 as ext_source,
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1 as handle, zwlr_foreign_toplevel_manager_v1 as foreign,
};
type ExtManager = ext_mgr::ExtDataControlManagerV1;
type ExtDevice = ext_dev::ExtDataControlDeviceV1;
type ExtOffer = ext_offer::ExtDataControlOfferV1;
type ExtSource = ext_source::ExtDataControlSourceV1;
type Foreign = foreign::ZwlrForeignToplevelManagerV1;
type Handle = handle::ZwlrForeignToplevelHandleV1;

#[derive(Clone)]
enum Control {
    Ext(ExtManager, ExtDevice),
    Wlr(Manager, Device),
    Focused,
}
type Manager = mgr::ZwlrDataControlManagerV1;
type Keyboard = keys::ZwpVirtualKeyboardManagerV1;
type Device = dev::ZwlrDataControlDeviceV1;
type Offer = offer::ZwlrDataControlOfferV1;
type Source = source::ZwlrDataControlSourceV1;
type Seat = wl_seat::WlSeat;
type Output = wl_output::WlOutput;
type Top = top::ZcosmicToplevelHandleV1;
type Info = info::ZcosmicToplevelInfoV1;
type Tx = async_channel::Sender<Msg>;

#[derive(Default, Clone)]
struct Focus {
    id: u32,
    app: String,
    screen: String,
}
#[derive(Default)]
struct State {
    manager: Option<Manager>,
    ext: Option<ExtManager>,
    layer: bool,
    cosmic: bool,
    foreign: Option<u32>,
    keys: Option<Keyboard>,
    seat: Option<Seat>,
    focus: Arc<Mutex<Focus>>,
    windows: HashMap<u32, Focus>,
    screens: HashMap<u32, String>,
    names: HashMap<u32, Vec<String>>,
    opt: Arc<Mutex<Settings>>,
    tx: Option<Tx>,
    jobs: Arc<AtomicUsize>,
}
#[derive(Clone)]
pub struct Clipboard {
    conn: Connection,
    q: QueueHandle<State>,
    control: Control,
    pub layer: bool,
    target: Focus,
    tracks_focus: bool,
    seat: Seat,
    keys: Option<Keyboard>,
    focus: Arc<Mutex<Focus>>,
    pub opt: Arc<Mutex<Settings>>,
    tx: Tx,
}
impl Clipboard {
    pub fn connect(opt: Settings, tx: Tx) -> Result<Self> {
        let conn = Connection::connect_to_env()?;
        let mut queue = conn.new_event_queue::<State>();
        let q = queue.handle();
        let mut state = State {
            opt: Arc::new(Mutex::new(opt)),
            tx: Some(tx.clone()),
            ..State::default()
        };
        let registry = conn.display().get_registry(&q, ());
        queue.roundtrip(&mut state)?;
        let seat = state
            .seat
            .clone()
            .context(tr("Нет устройств ввода", "No input devices"))?;
        if !state.cosmic
            && let Some(id) = state.foreign
        {
            registry.bind::<Foreign, _, _>(id, 1, &q, ());
        }
        // Populate output names and the initial active window before grabbing focus.
        queue.roundtrip(&mut state)?;
        let control = if let Some(m) = state.ext.take() {
            let device = m.get_data_device(&seat, &q, ());
            Control::Ext(m, device)
        } else if let Some(m) = state.manager.take() {
            let device = m.get_data_device(&seat, &q, ());
            Control::Wlr(m, device)
        } else {
            Control::Focused
        };
        conn.flush()?;
        let this = Self {
            conn,
            q,
            layer: state.layer && !matches!(&control, Control::Focused),
            target: Focus::default(),
            tracks_focus: state.cosmic || state.foreign.is_some(),
            control,
            seat,
            keys: state.keys.clone(),
            opt: state.opt.clone(),
            focus: state.focus.clone(),
            tx: tx.clone(),
        };
        thread::Builder::new()
            .name("fuguhub-wayland".into())
            .spawn(move || {
                while queue.blocking_dispatch(&mut state).is_ok() {}
                let _ = tx.send_blocking(Msg::Error(
                    tr("Соединение с Wayland потеряно", "Wayland connection lost").into(),
                ));
            })?;
        Ok(this)
    }
    pub fn begin_selection(&mut self) -> String {
        self.target = self.focus.lock().unwrap().clone();
        self.target.screen.clone()
    }
    pub fn monitors(&self) -> bool {
        !matches!(self.control, Control::Focused)
    }
    pub fn mode(&self) -> &'static str {
        match self.control {
            Control::Ext(..) => "ext-data-control",
            Control::Wlr(..) => "wlr-data-control",
            Control::Focused => "focused",
        }
    }
    pub fn can_paste(&self) -> bool {
        self.monitors() && self.layer && self.tracks_focus && self.keys.is_some()
    }
    pub fn publish(&self, parts: Arc<Parts>) -> Result<()> {
        macro_rules! publish {
            ($mgr:expr,$dev:expr) => {{
                let source = $mgr.create_data_source(&self.q, parts.clone());
                for name in parts.keys() {
                    source.offer(name.clone())
                }
                source.offer(MARK.into());
                $dev.set_selection(Some(&source));
                source.id()
            }};
        }
        let source = match &self.control {
            Control::Ext(m, d) => publish!(m, d),
            Control::Wlr(m, d) => publish!(m, d),
            Control::Focused => anyhow::bail!("Clipboard needs window focus"),
        };
        self.conn.flush()?;
        if self.opt.lock().unwrap().paste && self.can_paste() && self.target.id != 0 {
            let this = self.clone();
            let target = self.target.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(170));
                if this.conn.object_info(source).is_ok()
                    && target.id == this.focus.lock().unwrap().id
                    && let Err(e) = this.paste(&target.app)
                {
                    let _ = this.tx.try_send(Msg::Error(e.to_string()));
                }
            });
        }
        Ok(())
    }
    fn paste(&self, app: &str) -> Result<()> {
        let keyboard = self
            .keys
            .as_ref()
            .context(tr("Нет virtual-keyboard", "Virtual keyboard unavailable"))?;
        let ctx = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let map =
            xkb::Keymap::new_from_names(&ctx, "", "", "us", "", None, xkb::KEYMAP_COMPILE_NO_FLAGS)
                .context(tr(
                    "Не удалось создать раскладку",
                    "Could not create keyboard layout",
                ))?;
        let data = map.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1);
        let mut fd = tempfile::tempfile()?;
        fd.write_all(data.as_bytes())?;
        fd.write_all(&[0])?;
        fd.rewind()?;
        let term = [
            "cosmicterm",
            "terminal",
            "kitty",
            "alacritty",
            "wezterm",
            "konsole",
            "foot",
        ]
        .iter()
        .any(|n| app.to_ascii_lowercase().contains(n));
        let vk = keyboard.create_virtual_keyboard(&self.seat, &self.q, ());
        vk.keymap(1, fd.as_fd(), (data.len() + 1) as u32);
        let mut mask = 1 << map.mod_get_index("Control");
        let mut time = (store::now() * 1000.) as u64 as u32;
        // COSMIC expects both physical modifier keys and the matching XKB mask.
        let mut key = |code, pressed| {
            time = time.wrapping_add(1);
            vk.key(time, code, pressed);
        };
        key(29, 1);
        if term {
            key(42, 1);
            mask |= 1 << map.mod_get_index("Shift")
        }
        vk.modifiers(mask, 0, 0, 0);
        key(47, 1);
        key(47, 0);
        if term {
            key(42, 0)
        }
        key(29, 0);
        vk.modifiers(0, 0, 0, 0);
        vk.destroy();
        self.conn.flush()?;
        Ok(())
    }
}
delegate_noop!(State:ignore Seat);
delegate_noop!(State:ignore Manager);
delegate_noop!(State:ignore ExtManager);
delegate_noop!(State:ignore Keyboard);
delegate_noop!(State:ignore vk::ZwpVirtualKeyboardV1);
impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        s: &mut Self,
        r: &wl_registry::WlRegistry,
        e: wl_registry::Event,
        _: &(),
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = e
        {
            match interface.as_str() {
                "wl_seat" if s.seat.is_none() => s.seat = Some(r.bind(name, 1, q, ())),
                "wl_output" if version >= 4 => {
                    r.bind::<Output, _, _>(name, 4, q, ());
                }
                "zwlr_layer_shell_v1" => s.layer = true,
                "zwlr_foreign_toplevel_manager_v1" => s.foreign = Some(name),
                "ext_data_control_manager_v1" => s.ext = Some(r.bind(name, 1, q, ())),
                "zwlr_data_control_manager_v1" => s.manager = Some(r.bind(name, 1, q, ())),
                "zwp_virtual_keyboard_manager_v1" => s.keys = Some(r.bind(name, 1, q, ())),
                "zcosmic_toplevel_info_v1" => {
                    s.cosmic = true;
                    r.bind::<Info, _, _>(name, 1, q, ());
                }
                _ => {}
            }
        }
    }
}
impl Dispatch<Output, ()> for State {
    fn event(
        s: &mut Self,
        o: &Output,
        e: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = e {
            s.screens.insert(o.id().protocol_id(), name);
        }
    }
}
// Both toplevel protocols use the same events for the fields we track.
macro_rules! toplevel {
($im:ident,$info:ident,$top:ident,$event:ident,$active:expr)=>{
impl Dispatch<$info, ()> for State {
    event_created_child!(State,$info,[0=>($top,())]);
    fn event(
        _: &mut Self,
        _: &$info,
        _: $im::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<$top, ()> for State {
    fn event(s: &mut Self, t: &$top, e: $event::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let id = t.id().protocol_id();
        let w = s.windows.entry(id).or_default();
        w.id = id;
        let mut f = s.focus.lock().unwrap();
        match e {
            $event::Event::AppId { app_id } => w.app = app_id,
            $event::Event::OutputEnter { output } => {
                w.screen = s
                    .screens
                    .get(&output.id().protocol_id())
                    .cloned()
                    .unwrap_or_default()
            }
            $event::Event::State { state } => {
                if state.as_chunks::<4>().0.contains(&($active as u32).to_ne_bytes()) {
                    *f = w.clone()
                } else if f.id == id {
                    *f = Focus::default()
                }
            }
            $event::Event::Closed => {
                if f.id == id {
                    *f = Focus::default()
                }
                s.windows.remove(&id);
                t.destroy();
                return;
            }
            _ => {}
        }
        if f.id == id {
            *f = w.clone()
        }
    }
}

};}
toplevel!(info, Info, Top, top, top::State::Activated);
toplevel!(foreign, Foreign, Handle, handle, handle::State::Activated);
fn read_pipe(mut fd: File, start: Instant) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut buf = [0; 65536];
    loop {
        let wait = Duration::from_secs(5)
            .checked_sub(start.elapsed())
            .context(tr("Истекло время передачи", "Transfer timed out"))?;
        let mut pollfd = [PollFd::new(&fd, PollFlags::IN)];
        ensure!(
            poll(&mut pollfd, Some(&wait.try_into()?))? > 0,
            tr("Нет данных", "No data")
        );
        let n = fd.read(&mut buf)?;
        if n == 0 {
            return Ok(bytes);
        }
        ensure!(
            bytes.len() + n <= MAX,
            tr("Превышен размер записи", "Item size limit exceeded")
        );
        bytes.extend_from_slice(&buf[..n]);
    }
}
// EXT also advertises primary selection. Its offers must never enter history.
macro_rules! data_control {
($device_ty:ident,$offer_ty:ident,$source_ty:ident,$dev:ident,$offer:ident,$source:ident)=>{
impl Dispatch<$offer_ty, ()> for State {
    fn event(
        s: &mut Self,
        o: &$offer_ty,
        e: $offer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let $offer::Event::Offer { mime_type } = e

        {
            let names=s.names.entry(o.id().protocol_id()).or_default(); if names.len()<=128{names.push(mime_type)}
        }
    }
}
impl Dispatch<$device_ty, ()> for State {
    event_created_child!(State,$device_ty,[0=>($offer_ty,())]);
    fn event(
        s: &mut Self,
        d: &$device_ty,
        e: $dev::Event,
        _: &(),
        conn: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match e {
            $dev::Event::Selection { id:Some(o) } => {
                let names=s.names.remove(&o.id().protocol_id()).unwrap_or_default();
                    let types = store::allowed(&names, &s.opt.lock().unwrap());
                    if !types.is_empty() && s.jobs.load(Ordering::Relaxed) < 4 {
                        let mut pipes = vec![];
                        for n in types {
                            if let Ok((read, write)) = pipe_with(PipeFlags::CLOEXEC) {
                                o.receive(n.clone(), write.as_fd());
                                pipes.push((n, File::from(read)));
                            }
                        }
                        let source = s.focus.lock().unwrap().app.clone();
                        let tx = s.tx.clone().unwrap();
                        let jobs = s.jobs.clone();
                        jobs.fetch_add(1, Ordering::Relaxed);
                        let stamp = store::now();
                        thread::spawn(move || {
                            let mut parts = Parts::new();
                            let mut size = 0;
                            let start = Instant::now();
                            for (name, file) in pipes {
                                if let Ok(bytes) = read_pipe(file, start)
                                    && !bytes.is_empty()
                                    && size + bytes.len() <= 48 * 1024 * 1024
                                {
                                    size += bytes.len();
                                    parts.insert(name, bytes);
                                }
                            }
                            if let Ok(c) = Capture::new(source, parts, stamp) {
                                let _ = tx.send_blocking(Msg::Captured(Arc::new(c)));
                            }
                            jobs.fetch_sub(1, Ordering::Relaxed);
                        });
                    }
                    o.destroy();
                    let _ = conn.flush();
            }
            $dev::Event::PrimarySelection{id:Some(o)}=>{
                s.names.remove(&o.id().protocol_id());
                o.destroy();
            }
            $dev::Event::Finished => {
                d.destroy();
                let _ = s.tx.as_ref().unwrap().try_send(Msg::Error(
                    tr(
                        "Запись остановлена композитором",
                        "Clipboard monitoring stopped by compositor",
                    )
                    .into(),
                ));
            }
            _ => {}
        }
    }
}
impl Dispatch<$source_ty, Arc<Parts>> for State {
    fn event(
        _: &mut Self,
        src: &$source_ty,
        e: $source::Event,
        parts: &Arc<Parts>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match e {
            $source::Event::Send { mime_type, fd } => {
                let data = parts.clone();
                thread::spawn(move || {
                    let mut file = File::from(fd);
                    if let Some(bytes) = data.get(&mime_type) {
                        let _ = file.write_all(bytes);
                    } else if mime_type == MARK {
                        let _ = file.write_all(b"1");
                    }
                });
            }
            $source::Event::Cancelled => src.destroy(),
            _ => {}
        }
    }
}

};}
data_control!(Device, Offer, Source, dev, offer, source);
data_control!(
    ExtDevice, ExtOffer, ExtSource, ext_dev, ext_offer, ext_source
);

// Standard wl_data_device through the focused iced window. No background reads.
use cosmic::iced::clipboard::mime::{AllowedMimeTypes, AsMimeTypes};
use std::borrow::Cow;
pub struct Selection(pub Arc<Parts>);
impl AsMimeTypes for Selection {
    fn available(&self) -> Cow<'static, [String]> {
        Cow::Owned(self.0.keys().cloned().collect())
    }
    fn as_bytes(&self, mime: &str) -> Option<Cow<'static, [u8]>> {
        self.0.get(mime).cloned().map(Cow::Owned)
    }
}
pub struct Import(pub Parts);
impl AllowedMimeTypes for Import {
    fn allowed() -> Cow<'static, [String]> {
        Cow::Owned(
            [
                "text/uri-list",
                store::TEXT,
                "text/plain",
                "UTF8_STRING",
                "image/png",
                "image/jpeg",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
        )
    }
}
impl TryFrom<(Vec<u8>, String)> for Import {
    type Error = ();
    fn try_from((data, mime): (Vec<u8>, String)) -> Result<Self, ()> {
        if data.is_empty() || data.len() > MAX {
            return Err(());
        }
        Ok(Self(Parts::from([(mime, data)])))
    }
}

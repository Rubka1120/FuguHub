#![forbid(unsafe_code)]
mod appearance;
mod catalog;
mod clipboard;
mod lang;
mod portal;
mod shortcut;
mod store;
mod ui;
mod view;
use crate::lang::tr;
use crate::ui::Msg;
use anyhow::{Context, Result, bail};
use cosmic::iced;
use std::{
    env, fs,
    os::unix::{fs::DirBuilderExt, net::UnixDatagram},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
    thread,
    time::Duration,
};

static BUS: OnceLock<async_channel::Receiver<Msg>> = OnceLock::new();
const COMMANDS: &[&str] = &[
    "--toggle",
    "--daemon",
    "--emoji",
    "--symbols",
    "--kaomoji",
    "--settings",
    "--quit",
];
fn location() -> Result<PathBuf> {
    let dir = PathBuf::from(
        env::var_os("XDG_RUNTIME_DIR").context(tr("Нет сеанса Wayland", "No Wayland session"))?,
    )
    .join("fuguhub");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    let display = env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
    let name = Path::new(&display)
        .file_name()
        .context("WAYLAND_DISPLAY")?
        .to_string_lossy();
    Ok(dir.join(format!("{name}.sock")))
}
fn data_path() -> Result<PathBuf> {
    let base = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or(PathBuf::from(env::var_os("HOME").context("HOME")?).join(".local/share"));
    let dir = base.join("fuguhub");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    Ok(dir.join("history.sqlite3"))
}
fn forward(path: &Path, cmd: &str) -> bool {
    UnixDatagram::unbound()
        .and_then(|s| {
            s.set_write_timeout(Some(Duration::from_millis(300)))?;
            s.send_to(cmd.as_bytes(), path)
        })
        .is_ok()
}
struct Panel(cosmic::app::Core);
impl Panel {
    fn ask(cmd: &str) {
        if location().is_ok_and(|p| forward(&p, cmd)) {
            return;
        }
        if let Ok(exe) = env::current_exe() {
            let child = Command::new(exe)
                .env_remove("WAYLAND_SOCKET")
                .env_remove("X_PRIVILEGED_WAYLAND_SOCKET")
                .arg(cmd)
                .stdin(Stdio::null())
                .spawn();
            if let Ok(mut child) = child {
                thread::spawn(move || {
                    let _ = child.wait();
                });
            }
        }
    }
}
#[derive(Clone, Debug)]
enum Click {
    Toggle,
}
impl cosmic::Application for Panel {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Click;
    const APP_ID: &'static str = "local.FuguHub.Panel";
    fn core(&self) -> &cosmic::app::Core {
        &self.0
    }
    fn core_mut(&mut self) -> &mut cosmic::app::Core {
        &mut self.0
    }
    fn init(core: cosmic::app::Core, _: ()) -> (Self, cosmic::app::Task<Click>) {
        Self::ask("--daemon");
        (Self(core), cosmic::app::Task::none())
    }
    fn update(&mut self, _: Click) -> cosmic::app::Task<Click> {
        Self::ask("--toggle");
        cosmic::app::Task::none()
    }
    fn view(&self) -> cosmic::Element<'_, Click> {
        self.0
            .applet
            .icon_button("edit-paste-symbolic")
            .on_press(Click::Toggle)
            .into()
    }
    fn view_window(&self, _: iced::window::Id) -> cosmic::Element<'_, Click> {
        self.view()
    }
}
fn main() -> Result<()> {
    rustix::process::umask(rustix::fs::Mode::from_raw_mode(0o077));
    let cmd = env::args().nth(1).unwrap_or_else(|| "--toggle".into());
    if cmd == "--panel" {
        return cosmic::applet::run::<Panel>(()).map_err(|e| anyhow::anyhow!("{e}"));
    }
    if cmd == "--version" {
        println!("FuguHub {} (Rust)", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if !COMMANDS.contains(&cmd.as_str()) {
        println!("fuguhub {} | --panel | --version", COMMANDS.join(" | "));
        return Ok(());
    }
    let path = location()?;
    if forward(&path, &cmd) || cmd == "--quit" {
        return Ok(());
    }
    let lock = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path.with_extension("sock.lock"))?;
    if lock.try_lock().is_err() {
        for _ in 0..15 {
            thread::sleep(Duration::from_millis(20));
            if forward(&path, &cmd) {
                return Ok(());
            }
        }
        bail!(tr(
            "Запущенная служба FuguHub не отвечает",
            "FuguHub is not responding"
        ))
    }
    if path.exists() {
        fs::remove_file(&path)?
    }
    let socket = UnixDatagram::bind(&path)?;
    let db = store::Store::open(&data_path()?)?;
    db.opt.language.apply();
    let (tx, rx) = async_channel::bounded(32);
    let clip = clipboard::Clipboard::connect(db.opt.clone(), tx.clone())?;
    eprintln!(
        "FuguHub: clipboard={}, layer-shell={}, virtual-keyboard={}",
        clip.mode(),
        clip.layer,
        clip.can_paste()
    );
    let hub = ui::Hub::new(db, clip, tx.clone())?;
    BUS.set(rx)
        .map_err(|_| anyhow::anyhow!(tr("Повторный запуск", "Already running")))?;
    tx.try_send(Msg::Command(cmd))
        .map_err(|_| anyhow::anyhow!(tr("Команда не принята", "Command rejected")))?;
    thread::spawn(move || {
        let mut buf = [0; 80];
        while let Ok(n) = socket.recv(&mut buf) {
            if let Ok(c) = std::str::from_utf8(&buf[..n])
                && COMMANDS.contains(&c)
                && tx.send_blocking(Msg::Command(c.into())).is_err()
            {
                break;
            }
        }
    });
    let state = std::cell::RefCell::new(Some(hub));
    let result = iced::daemon(
        move || state.take().expect("FuguHub must initialize only once"),
        ui::Hub::update,
        ui::Hub::view,
    )
    .settings(iced::Settings {
        id: Some("local.FuguHub".into()),
        fonts: vec![
            include_bytes!("../data/NotoColorEmoji.ttf")
                .as_slice()
                .into(),
        ],
        is_daemon: true,
        ..Default::default()
    })
    .theme(|hub: &ui::Hub, _| hub.theme.clone())
    .style(|_, theme| iced::theme::Style {
        background_color: iced::Color::TRANSPARENT,
        text_color: theme.palette().text,
        icon_color: theme.palette().text,
    })
    .subscription(ui::Hub::subscription)
    .run();
    let _ = fs::remove_file(path);
    result.map_err(|e| anyhow::anyhow!("{e}"))
}

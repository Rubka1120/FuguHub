use crate::lang::tr;
use anyhow::{Context, Result, bail, ensure};
use cosmic::iced::keyboard::Key;
use cosmic::iced::keyboard::Modifiers as Mods;
use cosmic_settings_config::shortcuts::{self, Action, Binding, Modifiers};
use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{MapAccess, Visitor},
};
use std::{env, fmt, fs, io::Write, path::PathBuf};
use xkbcommon::xkb;

// Keep a sequence: COSMIC's Binding equality ignores keycode-only entries.
// Unknown actions must fail parsing instead of being silently disabled.
#[derive(Default, Debug)]
struct Map(Vec<(Binding, Action)>);
impl<'de> Deserialize<'de> for Map {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Read;
        impl<'de> Visitor<'de> for Read {
            type Value = Map;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str(tr("карта клавиш COSMIC", "COSMIC shortcut map"))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Map, A::Error> {
                let mut list = Vec::new();
                while let Some(entry) = a.next_entry()? {
                    list.push(entry)
                }
                Ok(Map(list))
            }
        }
        d.deserialize_map(Read)
    }
}
impl Serialize for Map {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(self.0.iter().map(|(k, v)| (k, v)))
    }
}
fn same(a: &Binding, b: &Binding) -> bool {
    a == b && a.keycode == b.keycode
}
fn mine(b: &Binding, a: &Action) -> bool {
    b.description.as_deref() == Some("FuguHub")
        && matches!(a,Action::Spawn(cmd) if cmd.ends_with("fuguhub --toggle")||cmd.ends_with("fuguhub' --toggle")||cmd.ends_with("fuguhub\" --toggle"))
}
fn read(path: &std::path::Path) -> Result<String> {
    match fs::read_to_string(path) {
        Ok(s) => Ok(s),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok("{}".into()),
        Err(e) => Err(e.into()),
    }
}
fn atomic(path: &std::path::Path, s: &str) -> Result<()> {
    let dir = path
        .parent()
        .context(tr("Нет каталога", "Missing directory"))?;
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(s.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}
pub fn default_key() -> Binding {
    Binding::new(Modifiers::new().logo(), Some(xkb::Keysym::v))
}
pub fn display(key: &Binding) -> String {
    let label = key.to_string();
    let mut fields = label.split('+').map(str::to_string).collect::<Vec<_>>();
    if let Some(last) = fields.last_mut()
        && last.len() == 1
    {
        last.make_ascii_uppercase()
    }
    fields.join(" + ")
}
pub fn letter(key: &Key) -> Option<char> {
    let Key::Character(s) = key else { return None };
    let c = s.chars().next()?.to_lowercase().next()?;
    // COSMIC uses Latin bindings for the corresponding Russian layout keys.
    let ru = "ёйцукенгшщзхъфывапролджэячсмитьбю";
    let us = "`qwertyuiop[]asdfghjkl;'zxcvbnm,.";
    Some(
        ru.chars()
            .position(|v| v == c)
            .and_then(|i| us.chars().nth(i))
            .unwrap_or(c),
    )
}
pub fn parse(key: Key, mods: Mods) -> Result<Option<Binding>> {
    use cosmic::iced::keyboard::key::Named;
    if matches!(
        key,
        Key::Named(
            Named::Shift
                | Named::Control
                | Named::Alt
                | Named::Super
                | Named::Meta
                | Named::AltGraph
        )
    ) {
        return Ok(None);
    }
    let sym = if let Some(mut c) = letter(&key) {
        if mods.shift()
            && let Some(i) = "!@#$%^&*()_+{}:<>?~".find(c)
        {
            c = "1234567890-=[];,./`".as_bytes()[i] as char;
        }
        xkb::Keysym::from_char(c)
    } else {
        let Key::Named(named) = key else {
            bail!(tr("Эта клавиша не поддерживается", "Unsupported key"))
        };
        let name = match named {
            Named::ArrowLeft => "Left",
            Named::ArrowRight => "Right",
            Named::ArrowUp => "Up",
            Named::ArrowDown => "Down",
            Named::Enter => "Return",
            Named::PrintScreen => "Print",
            Named::PageUp => "Page_Up",
            Named::PageDown => "Page_Down",
            Named::Backspace => "BackSpace",
            _ => &format!("{named:?}"),
        };
        xkb::keysym_from_name(name, xkb::KEYSYM_NO_FLAGS)
    };
    ensure!(
        sym.raw() != 0,
        tr("Эта клавиша не поддерживается", "Unsupported key")
    );
    let binding = Binding::new(
        Modifiers {
            logo: mods.logo(),
            ctrl: mods.control(),
            alt: mods.alt(),
            shift: mods.shift(),
        },
        Some(sym),
    );
    ensure!(
        binding.is_set(),
        tr(
            "Добавь Super, Ctrl или Alt либо выбери клавишу F1–F12",
            "Add Super, Ctrl or Alt, or choose F1–F12"
        )
    );
    Ok(Some(binding))
}
#[derive(Clone, Debug)]
pub struct Conflict {
    pub binding: Binding,
    pub owner: String,
    existing: Option<(Binding, Action)>,
}
pub struct Shortcut {
    path: PathBuf,
    previous: PathBuf,
    defaults: Map,
    command: String,
    pub current: Option<Binding>,
}
pub fn cosmic() -> bool {
    env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .split(':')
        .any(|v| v.eq_ignore_ascii_case("COSMIC"))
}
impl Shortcut {
    pub fn new() -> Result<Self> {
        ensure!(cosmic(), "COSMIC shortcuts unavailable");
        let config = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or(PathBuf::from(env::var_os("HOME").context("HOME")?).join(".config"));
        let path = config.join("cosmic").join(shortcuts::ID).join("v1/custom");
        let previous = config.join("fuguhub/previous.ron");
        let defaults =
            cosmic::cosmic_config::ConfigGet::get::<Map>(&shortcuts::context()?, "defaults")
                .context(tr(
                    "Не удалось прочитать системные клавиши",
                    "Could not read system shortcuts",
                ))?;
        let exe = env::current_exe()?.to_string_lossy().to_string();
        let command = format!("'{}' --toggle", exe.replace('\'', "'\\''"));
        let mut this = Self {
            path,
            previous,
            defaults,
            command,
            current: None,
        };
        this.refresh()?;
        Ok(this)
    }
    pub fn refresh(&mut self) -> Result<()> {
        let keys: Map = ron::from_str(&read(&self.path)?)?;
        self.current = keys.0.into_iter().find(|(b, a)| mine(b, a)).map(|(b, _)| b);
        Ok(())
    }
    pub fn assign(
        &mut self,
        new: Option<Binding>,
        confirmed: Option<&Conflict>,
    ) -> Result<Option<Conflict>> {
        let raw = read(&self.path)?;
        let mut keys: Map = ron::from_str(&raw)?;
        let old = keys.0.iter().find(|(b, a)| mine(b, a)).cloned();
        if let Some(ref key) = new {
            let custom = keys.0.iter().find(|(k, _)| same(k, key));
            if let Some((b, a)) =
                custom.or_else(|| self.defaults.0.iter().find(|(k, _)| same(k, key)))
                && !mine(b, a)
                && *a != Action::Disable
            {
                let owner = b.description.clone().unwrap_or_else(|| {
                    tr("другое действие COSMIC", "another COSMIC action").into()
                });
                let conflict = Conflict {
                    binding: key.clone(),
                    owner,
                    existing: custom.cloned(),
                };
                if !confirmed
                    .is_some_and(|c| same(&c.binding, key) && c.existing == conflict.existing)
                {
                    return Ok(Some(conflict));
                }
            }
        }
        let mut previous: Option<(Binding, Action)> = if self.previous.exists() {
            ron::from_str(&fs::read_to_string(&self.previous)?)?
        } else {
            None
        };
        keys.0.retain(|(b, a)| !mine(b, a));
        if let Some((binding, _)) = old
            && let Some((b, a)) = previous.take()
            && same(&binding, &b)
            && !keys.0.iter().any(|(other, _)| same(other, &b))
        {
            keys.0.push((b, a));
        }
        if let Some(mut key) = new {
            previous = keys.0.iter().find(|(b, _)| same(b, &key)).cloned();
            keys.0.retain(|(b, _)| !same(b, &key));
            key.description = Some("FuguHub".into());
            keys.0.push((key, Action::Spawn(self.command.clone())));
        }
        let text = ron::ser::to_string_pretty(&keys, ron::ser::PrettyConfig::default())?;
        if read(&self.path)? != raw {
            bail!(tr(
                "Клавиши изменились, повтори назначение",
                "Shortcuts changed. Try assigning again"
            ))
        }
        atomic(&self.previous, &ron::to_string(&previous)?)?;
        atomic(&self.path, &text)?;
        self.refresh()?;
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn russian_and_latin_layouts() {
        for c in ["м", "V", "v"] {
            let key = parse(Key::Character(c.into()), Mods::LOGO)
                .unwrap()
                .unwrap();
            assert!(same(&key, &default_key()));
        }
    }

    #[test]
    fn conflict_requires_confirmation_and_restores_owner() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut keys = Shortcut {
            path: dir.path().join("custom"),
            previous: dir.path().join("backup"),
            defaults: Map::default(),
            command: "'/tmp/fuguhub' --toggle".into(),
            current: None,
        };
        let raw = r#"{(modifiers:[Super],key:"v",description:Some("Existing")):Spawn("existing"),(modifiers:[Super],key:"Print"):Spawn("other")}"#;
        fs::write(&keys.path, raw)?;
        let conflict = keys.assign(Some(default_key()), None)?.unwrap();
        assert_eq!(read(&keys.path)?, raw);
        assert!(keys.assign(Some(default_key()), Some(&conflict))?.is_none());
        assert!(same(keys.current.as_ref().unwrap(), &default_key()));
        keys.assign(None, None)?;
        assert!(keys.current.is_none());
        let restored: Map = ron::from_str(&read(&keys.path)?)?;
        assert_eq!(restored.0.len(), 2);
        for pair in ron::from_str::<Map>(raw)?.0 {
            assert!(restored.0.contains(&pair));
        }
        fs::write(&keys.path, "broken")?;
        assert!(keys.assign(Some(default_key()), None).is_err());
        assert_eq!(read(&keys.path)?, "broken");
        Ok(())
    }
}

use crate::{store::Settings, ui::Msg};
use ashpd::desktop::settings::{ColorScheme, Settings as Portal};
use cosmic::iced::{Color, Theme};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct System {
    dark: Option<bool>,
    accent: Option<[u8; 3]>,
}

pub const DEFAULT: [u8; 3] = [148, 94, 224];

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let channel = |x: f32, y: f32| x + t * (y - x);
    Color::from_rgb(channel(a.r, b.r), channel(a.g, b.g), channel(a.b, b.b))
}

pub fn muted(theme: &Theme) -> Color {
    let p = theme.palette();
    mix(p.text, p.background, 0.24)
}

fn readable(c: Color, text: Color, bg: Color, min: f32) -> Color {
    for n in 0..20 {
        let color = mix(c, text, n as f32 / 20.);
        if color.relative_contrast(bg) >= min {
            return color;
        }
    }
    text
}

pub fn link(theme: &Theme) -> Color {
    let p = theme.palette();
    readable(p.primary, p.text, p.background, 5.5)
}

impl System {
    pub fn accent(self, opt: &Settings) -> [u8; 3] {
        if opt.system_accent {
            self.accent.unwrap_or(DEFAULT)
        } else {
            opt.custom_color
        }
    }
    pub fn theme(self, opt: &Settings) -> Theme {
        let dark = match opt.theme {
            Mode::System => self.dark.unwrap_or(true),
            Mode::Light => false,
            Mode::Dark => true,
        };
        let [r, g, b] = self.accent(opt);
        let tint = Color::from_rgb8(r, g, b);
        let mut p = if dark { Theme::Dark } else { Theme::Light }.palette();
        let base = if dark {
            Color::from_rgb8(15, 15, 20)
        } else {
            Color::from_rgb8(252, 252, 255)
        };
        p.background = mix(base, tint, if dark { 0.15 } else { 0.10 });
        p.text = if dark {
            Color::from_rgb8(250, 249, 255)
        } else {
            Color::from_rgb8(28, 26, 34)
        };
        p.primary = readable(tint, p.text, p.background, 3.3);
        p.danger = readable(p.danger, p.text, p.background, 5.0);
        Theme::custom("FuguHub", p)
    }
}

fn rgb(c: ashpd::desktop::Color) -> Option<[u8; 3]> {
    let channels = [c.red(), c.green(), c.blue()];
    channels
        .iter()
        .all(|v| (0.0..=1.0).contains(v))
        .then(|| channels.map(|v| (v * 255.).round() as u8))
}

// Keep appearance independent of GlobalShortcuts, including on COSMIC.
pub fn watch(tx: async_channel::Sender<Msg>) -> async_channel::Sender<()> {
    let (refresh, requests) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return;
        };
        runtime.block_on(async {
            loop {
                if observe(&tx, &requests).await.is_ok() || requests.recv().await.is_err() {
                    break;
                }
            }
        });
    });
    refresh
}

async fn observe(
    tx: &async_channel::Sender<Msg>,
    requests: &async_channel::Receiver<()>,
) -> anyhow::Result<()> {
    let portal = Portal::new().await?;
    let mut scheme = portal.receive_color_scheme_changed().await?;
    let mut accent = portal.receive_accent_color_changed().await?;
    let mut last = None;
    loop {
        let (mode, color) = tokio::join!(portal.color_scheme(), portal.accent_color());
        let next = System {
            dark: match mode {
                Ok(ColorScheme::PreferDark) => Some(true),
                Ok(ColorScheme::PreferLight) => Some(false),
                _ => None,
            },
            accent: color.ok().and_then(rgb),
        };
        if last != Some(next) {
            tx.send(Msg::Appearance(next)).await?;
            last = Some(next);
        }
        tokio::select! {
            event=scheme.next()=>if event.is_none(){anyhow::bail!("portal closed")},
            event=accent.next()=>if event.is_none(){anyhow::bail!("portal closed")},
            request=requests.recv()=>if request.is_err(){return Ok(())},
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overrides_are_independent_and_survive_restart() {
        let sys = System {
            dark: Some(false),
            accent: Some([255, 112, 0]),
        };
        let mut opt: Settings = serde_json::from_str(r#"{"opacity":83}"#).unwrap();
        assert_eq!(sys.accent(&opt), [255, 112, 0]);
        assert!(sys.theme(&opt).palette().background.r > 0.85);
        opt.theme = Mode::Dark;
        assert!(sys.theme(&opt).palette().background.r < 0.3);
        opt.system_accent = false;
        opt.custom_color = [35, 172, 140];
        let saved: Settings = serde_json::from_str(&serde_json::to_string(&opt).unwrap()).unwrap();
        assert_eq!(saved.theme, Mode::Dark);
        assert_eq!(sys.accent(&saved), [35, 172, 140]);
        assert_eq!(saved.opacity, 83);
    }
    #[test]
    fn contrast_and_portal_fallback() {
        assert_eq!(rgb(ashpd::desktop::Color::new(-1., -1., -1.)), None);
        for dark in [true, false] {
            for color in [
                [0; 3],
                [255; 3],
                [255, 120, 0],
                [86, 18, 193],
                [0, 255, 255],
            ] {
                let t = System {
                    dark: Some(dark),
                    accent: Some(color),
                }
                .theme(&Settings::default());
                let p = t.palette();
                assert!(link(&t).relative_contrast(p.background) >= 5.5);
                assert!(muted(&t).relative_contrast(p.background) >= 4.5);
                assert!(p.primary.relative_contrast(p.background) >= 3.3);
            }
        }
    }
}

use crate::lang::tr;
use crate::{catalog, shortcut, ui::*};
use cosmic::iced::{
    self,
    Alignment::Center,
    Border, Color, Element, Font,
    Length::Fill,
    Padding,
    core::text::{Ellipsize, EllipsizeHeightLimit, Shaping, Wrapping},
    widget::{
        self as w, button, column, container, mouse_area, opaque, row, scrollable, slider, space,
        stack, text, text_input, toggler,
    },
    window,
};

type El<'a> = Element<'a, Msg>;
const WHITE: Color = Color::from_rgb(0.98, 0.96, 1.);
const MUTED: Color = Color::from_rgb(0.79, 0.74, 0.86);
const ACCENT: Color = Color::from_rgb(0.85, 0.74, 1.);
const WARN: Color = Color::from_rgb(1., 0.65, 0.64);
fn bg(color: Color, r: f32) -> w::container::Style {
    w::container::Style {
        background: Some(color.into()),
        border: Border::default().rounded(r),
        ..Default::default()
    }
}
fn panel(_: &iced::Theme) -> w::container::Style {
    bg(Color::from_rgba(0., 0., 0., 0.32), 12.)
}
fn title<'a>(s: impl Into<String>) -> El<'a> {
    text(s.into())
        .font(Font {
            weight: iced::font::Weight::Bold,
            ..Default::default()
        })
        .size(14)
        .into()
}
fn line<'a>(s: &'a str) -> w::Text<'a> {
    text(s)
        .width(Fill)
        .shaping(Shaping::Advanced)
        .wrapping(Wrapping::None)
        .ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)))
}
fn action<'a>(child: impl Into<El<'a>>, msg: Msg, on: bool) -> w::Button<'a, Msg> {
    button(child)
        .padding([3, 8])
        .style(move |_, status| {
            let alpha = match status {
                w::button::Status::Pressed => 0.34,
                w::button::Status::Hovered => 0.24,
                _ if on => 0.17,
                _ => 0.,
            };
            w::button::Style {
                background: Some(Color::from_rgba(0.85, 0.69, 1., alpha).into()),
                border: Border::default().rounded(11.),
                border_radius: 11.into(),
                text_color: WHITE,
                ..Default::default()
            }
        })
        .on_press(msg)
}
fn btn<'a>(s: impl Into<String>, msg: Msg) -> w::Button<'a, Msg> {
    action(
        container(text(s.into()).shaping(Shaping::Advanced)).center_y(24),
        msg,
        false,
    )
}
fn choice<'a>(s: &'a str, msg: Msg, on: bool, size: u16, h: u16) -> El<'a> {
    action(
        container(
            line(s)
                .font(if size == 23 || size == 16 && s != "◷" {
                    Font::with_name("Noto Color Emoji")
                } else {
                    Font::default()
                })
                .size(size)
                .align_x(Center),
        )
        .center(Fill),
        msg,
        on,
    )
    .padding(0)
    .height(h)
    .width(Fill)
    .into()
}
fn header(name: &str) -> El<'_> {
    row![
        btn(tr("‹  Назад", "‹  Back"), Msg::Back).width(106),
        container(title(name)).center_x(Fill),
        space().width(106)
    ]
    .align_y(Center)
    .into()
}
fn list<'a>(content: impl Into<El<'a>>) -> El<'a> {
    scrollable(
        container(content)
            .padding(Padding {
                right: 7.,
                ..Default::default()
            })
            .width(Fill),
    )
    .height(Fill)
    .width(Fill)
    .id("list")
    .on_scroll(|v| Msg::Scrolled(v.absolute_offset().y))
    .into()
}
fn at<'a>(content: impl Into<El<'a>>, x: f32, y: f32) -> El<'a> {
    container(content)
        .padding(Padding {
            left: x,
            top: y,
            ..Default::default()
        })
        .width(Fill)
        .height(Fill)
        .into()
}
fn curtain(msg: Msg) -> El<'static> {
    mouse_area(space().width(Fill).height(Fill))
        .on_press(msg)
        .on_right_press(Msg::Close)
        .into()
}

impl Hub {
    pub fn view(&self, id: window::Id) -> El<'_> {
        if self.window != Some(id) {
            return space().into();
        }
        let mut body = w::Column::new().spacing(7).width(Fill).height(Fill);
        body = body.push(
            container(container(space().width(30).height(2)).style(|_| bg(WHITE, 1.)))
                .center_x(Fill)
                .center_y(18),
        );
        if !self.error.is_empty() {
            body = body.push(action(line(&self.error).color(WARN), Msg::Dismiss, false).width(Fill))
        }
        if self.page == Page::Main {
            let mut tabs = w::Row::new().spacing(2);
            for (i, t) in catalog::tabs().iter().enumerate() {
                tabs = tabs.push(choice(t, Msg::Tab(i), i == self.tab, 14, 30))
            }
            body = body.push(tabs);
        }
        body = body.push(match self.page {
            Page::Main if self.tab == 0 => self.history(),
            Page::Main => self.picker(),
            Page::Settings => self.settings(),
            Page::Details(i) => self.details(i),
            Page::Clear => column![
                header(tr("Очистка", "Clear history")),
                text(tr(
                    "Удалить все незакреплённые записи?",
                    "Delete all unpinned items?"
                )),
                row![
                    btn(tr("Отмена", "Cancel"), Msg::Back),
                    action(
                        text(tr("Очистить историю", "Clear history")).color(WARN),
                        Msg::Clear,
                        true
                    )
                ]
                .spacing(10)
            ]
            .spacing(20)
            .into(),
        });
        let opacity = self.db.opt.opacity as f32 / 100.;
        let surface = container(body)
            .padding(Padding {
                left: 12.,
                right: 12.,
                bottom: 12.,
                top: 0.,
            })
            .width(WIDTH)
            .height(HEIGHT)
            .clip(true)
            .style(move |_| bg(Color::from_rgba(0.102, 0.041, 0.15, opacity), 17.));
        let mut layers = stack([
            curtain(Msg::Close),
            at(opaque(surface), self.pos.x, self.pos.y),
        ]);
        if let Some(i) = self.palette
            && let Some(p) = self.values.get(i).and_then(|s| catalog::palette(s))
        {
            let mut rows = w::Column::new().spacing(2);
            for (r, chunk) in p.chunks(6).enumerate() {
                let mut line = w::Row::new().spacing(2);
                for (j, &v) in chunk.iter().enumerate() {
                    line = line.push(choice(
                        v,
                        Msg::Tone(r * 6 + j),
                        v == self.preferred(&self.values[i]),
                        23,
                        42,
                    ));
                }
                for _ in chunk.len()..6 {
                    line = line.push(space().width(Fill));
                }
                rows = rows.push(line);
            }
            let panel = container(rows).width(300).padding(6).style(|_| {
                let mut s = bg(Color::from_rgb(0.19, 0.12, 0.25), 14.);
                s.border = s.border.width(1.).color(MUTED);
                s
            });
            let h = 44. * p.len().div_ceil(6) as f32 + 12.;
            let y = if self.menu_y > h + 40. {
                self.menu_y - h - 32.
            } else {
                (self.menu_y + 14.).min(HEIGHT - h - 6.)
            };
            let x = ((i % self.cols()) as f32 * 45. + 35. - 150.).clamp(8., WIDTH - 308.);
            layers = layers.push(curtain(Msg::Dismiss)).push(at(
                opaque(panel),
                self.pos.x + x,
                self.pos.y + y,
            ));
        }
        if let Some(id) = self.menu
            && let Some(r) = self.rows.iter().find(|r| r.id == id)
        {
            let item = |s: &'static str, k: &'static str, m, c| {
                action(
                    row![text(s).color(c).width(Fill), text(k).size(12).color(MUTED)]
                        .align_y(Center),
                    m,
                    false,
                )
                .width(Fill)
                .padding(9)
            };
            let menu = container(column![
                item(
                    tr("Подробности", "Details"),
                    "Ctrl+I",
                    Msg::Details(id),
                    WHITE
                ),
                item(
                    if r.pin {
                        tr("Открепить", "Unpin")
                    } else {
                        tr("Закрепить", "Pin")
                    },
                    "Ctrl+P",
                    Msg::Pin(id),
                    WHITE
                ),
                item(tr("Удалить", "Delete"), "Ctrl+D", Msg::Remove(id), WARN)
            ])
            .width(206)
            .padding(5)
            .style(|_| {
                let mut s = bg(Color::from_rgb(0.07, 0.05, 0.09), 12.);
                s.border = s.border.width(1.).color(Color::from_rgb(0.35, 0.29, 0.41));
                s
            });
            layers = layers.push(curtain(Msg::Dismiss)).push(at(
                opaque(menu),
                self.pos.x + WIDTH - 224.,
                self.pos.y + self.menu_y,
            ))
        }
        layers.width(Fill).height(Fill).into()
    }
    fn history(&self) -> El<'_> {
        let head = row![
            title(tr("Буфер обмена", "Clipboard")),
            space().width(Fill),
            btn("🗑", Msg::Confirm),
            btn("⚙", Msg::Settings)
        ]
        .align_y(Center)
        .spacing(5);
        let mut entries = w::Column::new().spacing(2);
        if !self.clip.monitors() && !self.db.opt.private {
            entries=entries.push(container(column![
                text(tr("Система не разрешает читать буфер в фоне. Добавляй вручную только несекретные данные.", "Background access unavailable. Only import non-sensitive data manually.")).size(13).color(MUTED),
                btn(tr("Добавить из буфера","Import from clipboard"),Msg::Import)
            ].spacing(5)).padding(8).style(panel));
        }
        if self.db.opt.private {
            entries = entries.push(
                text(tr(
                    "Приватный режим · запись приостановлена",
                    "Private mode · History paused",
                ))
                .size(13)
                .color(ACCENT),
            )
        }
        if self.rows.is_empty() {
            entries = entries.push(
                container(text(tr("История пуста", "No clipboard history")).color(MUTED))
                    .center_x(Fill)
                    .padding(24),
            )
        }
        for pin in [true, false] {
            let count = self.rows.iter().filter(|r| r.pin == pin).count();
            if count == 0 {
                continue;
            }
            entries = entries.push(
                container(
                    row![
                        title(if pin {
                            tr("⚑  Закреплено", "⚑  Pinned")
                        } else {
                            tr("◷  История", "◷  History")
                        }),
                        container(text(count.to_string()).size(12))
                            .padding([2, 8])
                            .style(panel)
                    ]
                    .align_y(Center)
                    .spacing(8),
                )
                .center_y(28),
            );
            for (idx, r) in self.rows.iter().enumerate().filter(|(_, r)| r.pin == pin) {
                let h = if r.kind == "image" { 62 } else { 32 };
                let icon: El = if let Some(handle) = self.thumbs.get(&r.id) {
                    w::Image::new(handle.clone()).width(56).height(56).into()
                } else {
                    container(
                        text(if r.kind == "files" { "▱" } else { "▤" })
                            .size(16)
                            .color(ACCENT),
                    )
                    .center(25)
                    .style(panel)
                    .into()
                };
                let label = if r.kind == "image" {
                    let dim = r
                        .label
                        .strip_prefix("Изображение ")
                        .or_else(|| r.label.strip_prefix("Image "))
                        .unwrap_or(&r.label);
                    text(format!("{} {dim}", tr("Изображение", "Image")))
                        .width(Fill)
                        .size(14)
                } else {
                    line(&r.label)
                };
                let content = row![icon, label].spacing(9).align_y(Center);
                let tile = row![
                    action(content, Msg::Use(r.id), false).width(Fill),
                    btn("⋮", Msg::Menu(r.id)).width(32)
                ]
                .align_y(Center)
                .height(h);
                let selected = idx == self.cursor;
                entries = entries.push(container(tile).style(move |_| {
                    bg(
                        Color::from_rgba(0.82, 0.65, 0.96, if selected { 0.16 } else { 0. }),
                        11.,
                    )
                }));
            }
        }
        column![head, list(entries)].spacing(6).height(Fill).into()
    }
    fn details(&self, i: i64) -> El<'_> {
        let Some(r) = self.rows.iter().find(|r| r.id == i) else {
            return header(tr("Запись удалена", "Item deleted"));
        };
        let Some((info, img)) = &self.detail else {
            return header(tr("Подробности", "Details"));
        };
        let preview: El = if let Some(handle) = img {
            container(w::Image::new(handle.clone()).width(Fill).height(Fill))
                .center(Fill)
                .into()
        } else {
            list(
                text(&info.text)
                    .width(Fill)
                    .shaping(Shaping::Advanced)
                    .wrapping(Wrapping::WordOrGlyph),
            )
        };
        let fact = |key: &'static str, value: String| {
            row![
                text(key).size(13).width(148).color(MUTED),
                text(value).width(Fill)
            ]
            .align_y(Center)
            .height(25)
        };
        let stamp = chrono::DateTime::from_timestamp(r.created as i64, 0)
            .map(|d| {
                d.with_timezone(&chrono::Local)
                    .format(tr("%d.%m.%Y %H:%M", "%Y-%m-%d %H:%M"))
                    .to_string()
            })
            .unwrap_or_default();
        let mut body = column![
            header(tr("Подробности", "Details")),
            container(preview)
                .style(panel)
                .padding(10)
                .height(Fill)
                .width(Fill),
            title(tr("ⓘ  Сведения", "ⓘ  Information")),
            fact(
                tr("Скопировано из", "Copied from"),
                if r.app.is_empty() {
                    tr("Неизвестно", "Unknown").into()
                } else {
                    r.app.clone()
                }
            ),
            fact(tr("Первая копия", "First copied"), stamp)
        ]
        .spacing(9);
        if img.is_some() {
            body = body.push(fact(tr("Размеры", "Dimensions"), info.text.clone()))
        }
        body.push(
            row![
                text(tr("Esc   назад", "Esc   Back")).color(MUTED).size(13),
                space().width(Fill),
                btn(
                    if self.db.opt.paste && self.clip.can_paste() {
                        tr("Enter   Вставить", "Enter   Paste")
                    } else {
                        tr("Enter   Копировать", "Enter   Copy")
                    },
                    Msg::Use(i)
                )
            ]
            .align_y(Center),
        )
        .height(Fill)
        .into()
    }
    fn picker(&self) -> El<'_> {
        let head: El = if self.tab != 1 {
            container(title(catalog::tabs()[self.tab]))
                .width(Fill)
                .into()
        } else {
            text_input(tr("Поиск", "Search"), &self.query)
                .on_input(Msg::Query)
                .id("query")
                .padding([8, 12])
                .into()
        };
        let mut page = column![
            row![head, btn("⚙", Msg::Settings)]
                .align_y(Center)
                .spacing(6)
        ]
        .height(Fill)
        .spacing(6);
        let n = self.group[self.tab];
        let labels = catalog::labels(self.tab);
        let cols = [0, 10, 4, 3][self.tab];
        for start in (0..labels.len()).step_by(cols) {
            let mut row = w::Row::new().spacing(2);
            for i in start..start + cols {
                row = if let Some(s) = labels.get(i) {
                    row.push(choice(
                        s,
                        Msg::Group(i),
                        i == n && self.query.is_empty(),
                        if self.tab == 1 { 16 } else { 13 },
                        27,
                    ))
                } else {
                    row.push(space().width(Fill))
                };
            }
            page = page.push(row)
        }
        let caption = if self.values.is_empty() {
            tr("Ничего не найдено", "No results")
        } else if !self.query.is_empty() {
            tr("Результаты", "Results")
        } else if self.tab == 1 {
            catalog::emoji_labels()[n]
        } else {
            labels[n]
        };
        if self.batch.is_empty() {
            page = page.push(
                row![text(caption).size(12).color(MUTED), space().width(Fill),]
                    .height(30)
                    .align_y(Center),
            )
        } else {
            page = page.push(
                row![
                    line(&self.batch)
                        .font(if self.tab == 1 {
                            Font::with_name("Noto Color Emoji")
                        } else {
                            Font::default()
                        })
                        .size(18),
                    btn("×", Msg::CancelBatch),
                    btn(
                        if self.db.opt.paste && self.clip.can_paste() {
                            tr("Вставить", "Paste")
                        } else {
                            tr("Копировать", "Copy")
                        },
                        Msg::SendBatch
                    )
                ]
                .align_y(Center),
            )
        }
        let mut grid = w::Column::new().spacing(2);
        let count = self.values.len().min(self.shown);
        for start in (0..count).step_by(self.cols()) {
            let mut row = w::Row::new().spacing(1);
            for i in start..start + self.cols() {
                row = if i < count {
                    let cell = choice(
                        self.preferred(&self.values[i]),
                        Msg::Pick(i),
                        self.cursor == i,
                        [0, 23, 15, 22][self.tab],
                        40,
                    );
                    if self.tab == 1 && catalog::palette(&self.values[i]).is_some() {
                        let arrow = action(
                            container(text("▾").size(12).color(WHITE)).center(Fill),
                            Msg::Palette(i),
                            false,
                        )
                        .padding(0)
                        .width(17)
                        .height(16);
                        row.push(
                            stack([
                                cell,
                                container(arrow).align_right(Fill).align_bottom(Fill).into(),
                            ])
                            .width(Fill)
                            .height(40),
                        )
                    } else {
                        row.push(cell)
                    }
                } else {
                    row.push(space().width(Fill))
                };
            }
            grid = grid.push(row)
        }
        if self.values.len() > count {
            grid = grid.push(btn(tr("Показать ещё", "Show more"), Msg::More).width(Fill))
        }
        page.push(list(grid)).into()
    }
    fn settings(&self) -> El<'_> {
        use Setting::*;
        let o = &self.db.opt;
        let switch = |name: &'static str, on: bool, set: Setting| {
            row![
                text(name).width(Fill),
                toggler(on).size(22).on_toggle(move |_| Msg::Set(set))
            ]
            .height(36)
            .align_y(Center)
        };
        fn group(items: w::Column<'_, Msg>) -> El<'_> {
            container(items)
                .padding([6, 12])
                .width(Fill)
                .style(panel)
                .into()
        }
        let mut keys = w::Column::new().spacing(5);
        if let Some(k) = &self.shortcut {
            let key = k
                .current
                .as_ref()
                .map(shortcut::display)
                .unwrap_or_else(|| tr("Назначить", "Assign").into());
            keys = keys.push(
                row![
                    text(tr("Открыть FuguHub", "Open FuguHub")).width(Fill),
                    action(
                        text(if self.recording {
                            tr("Нажми клавиши…", "Press keys…").to_string()
                        } else {
                            key
                        })
                        .color(ACCENT),
                        Msg::Record,
                        true
                    )
                    .padding([7, 13])
                ]
                .align_y(Center),
            );
            if self.recording {
                keys = keys.push(
                    text(tr(
                        "Нажми клавишу или сочетание. Esc — отмена.",
                        "Press a key or shortcut. Esc to cancel.",
                    ))
                    .color(MUTED)
                    .size(12),
                );
            } else if let Some(c) = &self.conflict {
                keys = keys
                    .push(
                        text(format!(
                            "{} {} · {}",
                            shortcut::display(&c.binding),
                            tr("уже занято", "is already in use"),
                            c.owner
                        ))
                        .color(WARN)
                        .size(13),
                    )
                    .push(row![
                        btn(tr("Отмена", "Cancel"), Msg::CancelKey),
                        btn(tr("Заменить", "Replace"), Msg::ConfirmKey)
                    ]);
            } else {
                let mut tools = row![btn(
                    tr("По умолчанию: Super + V", "Default: Super + V"),
                    Msg::DefaultKey
                )];
                if k.current.is_some() {
                    tools = tools.push(btn(tr("Снять", "Remove"), Msg::Unbind))
                }
                keys = keys.push(tools)
            }
        }
        if self.portal.is_some() {
            use crate::portal::Status;
            match &self.portal_status {
                Status::Checking => {
                    keys = keys.push(text(tr(
                        "Проверка системных сочетаний…",
                        "Checking global shortcuts…",
                    )))
                }
                Status::Ready(name) => {
                    let label = if name.is_empty() {
                        tr("Назначить", "Assign")
                    } else {
                        name.as_str()
                    };
                    keys = keys.push(
                        row![
                            text(tr("Открыть FuguHub", "Open FuguHub")).width(Fill),
                            btn(label, Msg::ConfigurePortal)
                        ]
                        .align_y(Center),
                    );
                }
                Status::Failed | Status::Unavailable => {
                    keys = keys
                        .push(
                            text(tr(
                                "Команда для привязки в настройках рабочего стола",
                                "Command to bind in desktop settings",
                            ))
                            .size(13)
                            .color(MUTED),
                        )
                        .push(text("fuguhub --toggle"));
                }
            }
        }
        if !self.key_error.is_empty() {
            keys = keys.push(text(&self.key_error).size(12).color(WARN))
        }
        let mut days = row![text(tr("Удалять через", "Delete after")).width(Fill)].align_y(Center);
        for (n, s) in [
            (0, tr("Никогда", "Never")),
            (1, tr("1 д.", "1 day")),
            (7, tr("7 д.", "7 days")),
            (30, tr("30 д.", "30 days")),
        ] {
            days =
                days.push(action(text(s).size(13), Msg::Set(Days(n)), o.days == n).padding([7, 9]))
        }
        use crate::lang::Language::{English, Russian, System};
        let mut languages = w::Row::new().spacing(4);
        for (language, label) in [
            (System, tr("Как в системе", "System default")),
            (Russian, "Русский"),
            (English, "English"),
        ] {
            languages = languages.push(choice(
                label,
                Msg::Set(Language(language)),
                o.language == language,
                14,
                32,
            ));
        }
        let area = column![
            title(tr("Горячая клавиша", "Keyboard shortcut")),
            group(keys),
            title(tr("Язык интерфейса", "Language")),
            group(column![languages]),
            title(tr("Конфиденциальность", "Privacy")),
            group(column![
                switch(tr("Приватный режим", "Private mode"), o.private, Private),
                switch(
                    tr("Пропускать пароли", "Skip passwords"),
                    o.passwords,
                    Passwords
                )
            ]),
            title(tr("История", "History")),
            group(
                column![
                    row![
                        text(tr("Размер истории", "History size")).width(Fill),
                        btn("−", Msg::Set(Limit(-10))),
                        text(o.limit.to_string()),
                        btn("+", Msg::Set(Limit(10)))
                    ]
                    .align_y(Center)
                    .spacing(8),
                    days
                ]
                .spacing(3)
            ),
            title(tr("Поведение", "Behavior")),
            group(column![
                switch(tr("Сохранять изображения", "Save images"), o.images, Images),
                if self.clip.can_paste() {
                    switch(
                        tr("Вставлять автоматически", "Paste automatically"),
                        o.paste,
                        Paste,
                    )
                } else {
                    row![
                        text(tr(
                            "Только копирование. Для вставки нажми Ctrl + V.",
                            "Copy only. Press Ctrl + V to paste."
                        ))
                        .size(13)
                        .color(MUTED)
                    ]
                    .height(36)
                    .align_y(Center)
                }
            ]),
            title(tr("Оформление", "Appearance")),
            group(column![
                row![
                    text(tr("Непрозрачность", "Opacity")).width(Fill),
                    slider(45..=100, o.opacity, |x| Msg::Set(Opacity(x))).width(176),
                    text(format!("{}%", o.opacity)).width(45)
                ]
                .align_y(Center)
                .spacing(12)
                .height(36)
            ]),
            repository_footer()
        ]
        .spacing(10);
        column![header(tr("Настройки", "Settings")), list(area)]
            .height(Fill)
            .spacing(10)
            .into()
    }
}

fn repository_footer() -> El<'static> {
    match repository_url(env!("CARGO_PKG_REPOSITORY")) {
        Some(url) => action(
            text(tr("FuguHub на GitHub ↗", "FuguHub on GitHub ↗"))
                .color(ACCENT)
                .size(13),
            Msg::OpenRepository(url),
            false,
        )
        .into(),
        None => text("FuguHub").color(MUTED).size(12).into(),
    }
}

fn repository_url(url: &str) -> Option<&str> {
    let path = url
        .trim()
        .strip_prefix("https://github.com/")?
        .trim_end_matches('/');
    let (owner, repo) = path.split_once('/')?;
    let valid = |s: &str| {
        !matches!(s, "" | "." | "..")
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    (valid(owner) && valid(repo)).then_some(url.trim())
}

#[cfg(test)]
mod tests {
    use super::repository_url;

    #[test]
    fn repository_footer_requires_a_project_url() {
        for missing in [
            "",
            "https://github.com/",
            "https://github.com/user",
            "file:///tmp",
            "https://github.com.example.org/user/project",
        ] {
            assert_eq!(repository_url(missing), None);
        }
        let example = "https://github.com/owner/example-project";
        assert_eq!(repository_url(example), Some(example));
    }
}

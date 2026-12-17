# FuguHub

[English](#english) · [Русский](#русский) · [Releases / Скачать](https://github.com/denkh2021-ui/FuguHub/releases)

<img src="docs/embedded-emoji.png" width="260" alt="Emoji skin tones"> <img src="docs/appearance-en.png" width="260" alt="Light theme with a custom teal accent"> <img src="docs/appearance-ru.png" width="260" alt="Тёмная тема с оранжевым акцентом">

## English

FuguHub by **Rubka1120** combines clipboard history, emoji, kaomoji and symbols in one panel for Linux on Wayland. It is written in Rust using libcosmic and iced.

### Quick start

1. Download **FuguHub-0.2.0-linux-x86_64.tar.gz** from [Releases](https://github.com/denkh2021-ui/FuguHub/releases). The prebuilt app needs Linux x86-64, Wayland, glibc 2.35 or newer, libgcc and libxkbcommon.
2. Extract the archive and open a terminal in the extracted folder. If upgrading, quit the previous version with `~/.local/bin/fuguhub --quit`.
3. Run `sh install.sh` and launch FuguHub from your application menu. You can also try `./fuguhub` without installing. Neither option needs Rust or administrator privileges.

For background history, keep FuguHub running. To start it at login, add `~/.local/bin/fuguhub --daemon` to your desktop's startup applications. COSMIC users can also add the panel applet.

### Appearance

Open **Settings → Appearance**. By default, FuguHub follows your desktop's light or dark preference and accent color. You can choose **Light** or **Dark** independently of the accent. Turn off **System accent** to pick one of eight colors or fine-tune the red, green and blue sliders. The preview shows the hex value. Opacity ranges from 45% to 100%.

FuguHub listens for changes through the XDG Settings portal. If a preference is unavailable, the fallback is dark mode or a purple accent for that setting. The panel uses a tint of the selected color and adjusts controls for contrast. Your choices persist across restarts.

### Shortcuts and Wayland support

On COSMIC, FuguHub assigns **Super+V** if available. To change it, click the shortcut in Settings and press your new combination. Escape cancels. Clear the binding before uninstalling to restore a previous action. Other desktops can use the GlobalShortcuts portal when available. Otherwise, bind `~/.local/bin/fuguhub --toggle` manually. If fuguhub is on your PATH, use the following examples.

Sway configuration

```
bindsym Mod4+v exec fuguhub --toggle
```

Inside the niri `binds` block

```
Super+V { spawn "fuguhub" "--toggle"; }
```

Background capture requires ext-data-control or wlr-data-control. If neither is available, import non-sensitive content manually while the window has focus. The floating panel uses layer-shell. Drag it by the top bar to save its position. Your window manager places regular windows. Automatic paste also needs a virtual keyboard and a way to verify the focused window. Use **Ctrl+V** when automatic paste is unavailable.

### Using the panel

- Pin text or images and open **Details** from the three-dot menu to see the full entry.
- Hold **Shift** to select several characters. Release it to insert the sequence or press Escape to cancel.
- Search emoji in English or Russian. Use the small arrow to pick a skin tone. FuguHub remembers it per emoji outside private mode.
- Choose the system language, Russian or English in Settings. Unsupported locales default to English.
- Browse 999 kaomoji entries in 13 categories. Expressions may appear in multiple categories. For personal additions, put a category number, a tab and an expression on each line of `~/.config/fuguhub/kaomoji.tsv`, then restart. Categories run from 1 to 13, excluding Recent. Cute is 12 and Annoyance is 13.

### Privacy

History and preferences are stored **without encryption** in `~/.local/share/fuguhub/history.sqlite3` by default. XDG paths are respected. The password filter excludes supported sensitive markers. Unmarked passwords may still be saved, and manual import may not have access to these markers. Enable private mode before copying secrets. Existing history is retained.

### Build and license

Use a recent stable Rust toolchain, Git, a C compiler, pkg-config, Wayland and xkbcommon development libraries. The color emoji font is bundled. Run `sh install.sh` in the project root to build and install. The repository build downloads dependencies. The release archive **FuguHub-0.2.0-source.tar.gz** includes them for offline builds with `cargo build --release --frozen`. Run `cargo test --release --locked` to test.

Available commands include `--toggle`, `--emoji`, `--kaomoji`, `--symbols`, `--settings`, `--daemon` and `--quit`. The catalog generation commands are [below](#обновление-подборок).

Copyright (c) 2026 Rubka1120. FuguHub's own code is licensed under [BSD-2-Clause](LICENSE). The combined application is distributed under [GNU GPL v3](data/GPL-3.0-LICENSE.txt). See [third-party notices](THIRD_PARTY_NOTICES.md).

---

## Русский

Автор проекта — **Rubka1120**.

Панель истории буфера, эмодзи, каомодзи и символов для рабочих столов Wayland. Прикладной код написан на Rust с libcosmic и iced.

Одна сборка работает в разных окружениях Wayland. При запуске FuguHub определяет доступные функции. [Совместимость](#совместимость-с-wayland) · [Управление](#управление) · [Хранение данных](#хранение)

## Быстрый запуск

В разделе [Releases](https://github.com/denkh2021-ui/FuguHub/releases) выбери **FuguHub-0.2.0-linux-x86_64.tar.gz**. Распакуй архив и открой файл `fuguhub` или выполни в распакованном каталоге `./fuguhub`. Чтобы добавить FuguHub в меню приложений, выполни `sh install.sh`. Установка доступна без прав администратора и без Rust. Перед обновлением заверши старую версию командой `~/.local/bin/fuguhub --quit`.

Готовая сборка предназначена для Linux x86-64 с Wayland. Ей нужны glibc 2.35 или новее, libgcc, libxkbcommon и системные библиотеки Wayland. На других архитектурах собери приложение из исходников.

## Сборка из исходников

Понадобятся современный стабильный Rust с Cargo, Git, компилятор C для зависимостей, pkg-config, системные библиотеки разработки Wayland и xkbcommon. Шрифт Noto Color Emoji встроен в приложение. Устанавливать его в систему не нужно. При сборке из репозитория Cargo загрузит зависимости. Архив **FuguHub-0.2.0-source.tar.gz** включает исходники зависимостей в каталоге `vendor`. Для сборки без сети с уже установленными инструментами выполни `cargo build --release --frozen` в корне распакованного архива.

В каталоге проекта выполни `sh install.sh`. Установщик копирует программу в ~/.local/bin и ярлыки в ~/.local/share/applications.

Запусти FuguHub через меню приложений. Для фонового запуска используй `~/.local/bin/fuguhub --daemon`. Автозапуск установщик не включает. Для запуска вместе с панелью COSMIC можно добавить апплет FuguHub.

## Совместимость с Wayland

При запуске FuguHub проверяет, какие протоколы доступны в текущем сеансе.

- Для фоновой истории нужен `ext-data-control-v1` или `zwlr_data_control_manager_v1`. Без них открывается обычное окно. Добавить текущее содержимое буфера в историю можно вручную. При ручном импорте метки паролей могут быть недоступны.
- Всплывающая панель использует layer-shell. Положение обычного окна определяет оконный менеджер.
- Автовставка требует виртуальной клавиатуры и возможности проверить активное окно. В остальных случаях нажми Ctrl+V в нужном приложении.

В изолированных сеансах COSMIC, Sway и niri проверены история и автовставка. В Hyprland и KWin проверена история. На Weston проверены выбор эмодзи и ручной импорт. На Mutter без GNOME Shell проверено открытие окна. Набор возможностей зависит от версии и настроек окружения.

## Сочетания за пределами COSMIC

Открой настройки FuguHub и назначь сочетание через системный диалог, если доступен портал GlobalShortcuts. Предложенное сочетание Super+V можно изменить в диалоге, если окружение это позволяет. Для работы портала FuguHub должен быть запущен.

Без портала назначь команду `~/.local/bin/fuguhub --toggle` в настройках рабочего стола. Ниже приведены примеры для систем, где ~/.local/bin есть в PATH.

Для Sway добавь строку в конфигурацию.

```
bindsym Mod4+v exec fuguhub --toggle
```

Для niri добавь строку в существующий блок binds.

```
Super+V { spawn "fuguhub" "--toggle"; }
```

## Оформление

Открой **Настройки → Оформление**. По умолчанию FuguHub использует светлую или тёмную тему и акцентный цвет рабочего стола. Можно выбрать «Светлая» или «Тёмная» и при этом оставить системный цвет.

Отключи **Цвет системы**, чтобы выбрать один из восьми оттенков или настроить красный, зелёный и синий каналы ползунками RGB. Рядом с образцом показан код HEX. Непрозрачность регулируется от 45 до 100%. Изменения видны сразу и сохраняются после перезапуска.

Приложение получает изменения через системный портал XDG Settings. Если окружение не сообщает тему, используется тёмная. Если недоступен цвет, используется фиолетовый. Акцент слегка окрашивает фон. Для читаемости оттенок элементов управления может отличаться от исходного.

## Язык интерфейса

В настройках открой «Язык интерфейса» и выбери «Как в системе», «Русский» или «English». Выбор применяется сразу и сохраняется после перезапуска. По умолчанию FuguHub использует язык системы. При запуске он проверяет LC_ALL, LC_MESSAGES, LANGUAGE и LANG. Для неподдерживаемых языков используется английский. Поиск доступен только на вкладке эмодзи и понимает английские и русские слова при любом языке интерфейса.

## Управление

В COSMIC при первом запуске FuguHub назначает Super+V, если сочетание свободно. Чтобы поменять его, открой настройки шестерёнкой, нажми кнопку рядом с «Открыть FuguHub» и нажми клавишу или сочетание. Esc отменяет запись. COSMIC ограничивает выбор одиночных клавиш.

Если сочетание занято, проверь имя владельца до нажатия «Заменить». При смене или снятии назначения FuguHub восстанавливает сохранённое действие. Перед удалением программы нажми «Снять». Глобальная привязка поддерживается в COSMIC через пользовательские настройки сочетаний. Резервная запись хранится в ~/.config/fuguhub/previous.ron.

Удерживай Shift и выбирай символы по очереди. Отпусти Shift для вставки всей строки или нажми Esc для отмены. Если автоматическая вставка выключена, строка останется в буфере. В меню ⋮ пункт «Подробности» показывает полный текст записи. В режиме layer-shell перетащи панель за верхнюю полоску. Позиция сохраняется при отпускании кнопки мыши и восстанавливается после повторного запуска. Если Wayland не передал имя экрана, FuguHub использует последнюю сохранённую позицию.

## Хранение

История и настройки сохраняются в ~/.local/share/fuguhub/history.sqlite3 без шифрования. Пути учитывают XDG. Фильтр паролей исключает записи с поддерживаемыми метками конфиденциальности. Пароль, скопированный как обычный текст без метки, может попасть в историю. Для чувствительных данных включи приватный режим до копирования. Он приостанавливает запись и сохраняет старую историю.

## Команды

`fuguhub --toggle` открывает и скрывает окно. Доступны `--emoji`, `--kaomoji`, `--symbols`, `--settings`, `--daemon` и `--quit`. Для проверки проекта выполни `cargo test --release --locked`. Источники и уведомления перечислены в [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Оттенки эмодзи

Нажми на маленький треугольник внизу эмодзи. Выбранный вариант вставится и станет основным для этого эмодзи. Первый вариант возвращает жёлтый цвет. Приватный режим не сохраняет новые предпочтения.

## Структура проекта

| Файлы | Назначение |
| --- | --- |
| `src/appearance.rs` | Тема, цвет и системный портал оформления |
| `src/main.rs` | Запуск, команды и апплет COSMIC |
| `src/clipboard.rs` | Протоколы Wayland, буфер и автовставка |
| `src/shortcut.rs`, `src/portal.rs` | Сочетания COSMIC и системный портал |
| `src/ui.rs`, `src/view.rs`, `src/lang.rs` | Поведение окна, интерфейс и языки |
| `src/store.rs`, `src/catalog.rs` | История, настройки и подборки |
| `data/`, `tools/` | Встроенные данные, лицензии и генераторы |

## Обновление подборок

Готовые таблицы включены в проект. Для повторной генерации символов и каомодзи запусти из корня проекта следующие команды.

```sh
mkdir -p target
curl -fsSL https://www.unicode.org/Public/17.0.0/ucd/UnicodeData.txt -o target/UnicodeData.txt
echo '2e1efc1dcb59c575eedf5ccae60f95229f706ee6d031835247d843c11d96470c  target/UnicodeData.txt' | sha256sum -c - &&
rustc --edition 2024 tools/catalogs.rs -o target/catalogs &&
target/catalogs target/UnicodeData.txt
```

Для обновления английских поисковых слов из CLDR 48 без изменения русских аннотаций используй генератор на Rust.

```sh
mkdir -p target
for part in annotations annotationsDerived; do
    curl -fsSL "https://raw.githubusercontent.com/unicode-org/cldr/release-48/common/$part/en.xml" -o "target/$part.xml" || exit 1
done
cargo run --locked --release --example emoji_search -- target/annotations.xml target/annotationsDerived.xml
```


## Лицензии

Copyright (c) 2026 Rubka1120. Собственный код FuguHub доступен по [BSD-2-Clause](LICENSE). При распространении сохраняй уведомление об авторских правах, условия и отказ от гарантий. Лицензии зависимостей и данных указаны в [уведомлениях](THIRD_PARTY_NOTICES.md).

Готовое приложение в целом распространяется по [GNU GPL v3](data/GPL-3.0-LICENSE.txt). Полные исходники соответствующей версии, включая зависимости, находятся в архиве `FuguHub-0.2.0-source.tar.gz` рядом с готовой сборкой в том же выпуске.

## Каомодзи

Встроенная подборка Rubka1120 с дополнениями содержит 999 записей в 13 категориях. В разделе «Милые» — 133 варианта, в «Недовольстве» — 129. Одно выражение может встретиться в нескольких категориях.

### Личные каомодзи

В файл `~/.config/fuguhub/kaomoji.tsv` можно добавить свои варианты. Каждая строка содержит номер категории, табуляцию и выражение. Категории идут от 1 до 13 в порядке вкладок без «Недавних». Для «Милых» используй 12, для «Недовольства» — 13. После перезапуска личные варианты появятся перед встроенными. Повторы внутри одной категории скрываются. Файл остаётся на компьютере и не входит в архивы.

# Данные FuguHub

Каталог эмодзи использует [Unicode Emoji 17.0](https://www.unicode.org/Public/17.0.0/emoji/emoji-test.txt) и русские аннотации CLDR 48 из [annotations](https://raw.githubusercontent.com/unicode-org/cldr/release-48/common/annotations/ru.xml) и [annotationsDerived](https://raw.githubusercontent.com/unicode-org/cldr/release-48/common/annotationsDerived/ru.xml). Поиск использует также [английские аннотации](https://raw.githubusercontent.com/unicode-org/cldr/release-48/common/annotations/en.xml) и [производные английские аннотации](https://raw.githubusercontent.com/unicode-org/cldr/release-48/common/annotationsDerived/en.xml) из того же выпуска. Добавлены русские синонимы. Версии со всеми оттенками хранятся в данных и группируются при показе.

Для имён знаков используется [UnicodeData 17.0](https://www.unicode.org/Public/17.0.0/ucd/UnicodeData.txt). Подборки символов и каомодзи создаёт tools/catalogs.rs. Автор исходной подборки каомодзи — Rubka1120. Файл tools/kaomoji-rubka1120.tsv распространяется по [BSD-2-Clause](LICENSE). Генератор дополняет подборку комбинациями текстовых элементов.

Уведомления Unicode License V3 приведены в [data/UNICODE-LICENSE.txt](data/UNICODE-LICENSE.txt) и [data/CLDR-48-LICENSE.txt](data/CLDR-48-LICENSE.txt). Распространяйте их вместе с данными и документацией программы.

## Цветной шрифт

В приложение встроен неизменённый [Noto Color Emoji](https://github.com/googlefonts/noto-emoji), Copyright 2013 Google LLC. Шрифт распространяется по [SIL Open Font License 1.1](data/NotoColorEmoji-LICENSE.txt). Копия взята из пакета noto-fonts-emoji 1:20260924-1. При распространении программы включайте текст лицензии шрифта из каталога data.

## Зависимости Rust

Состав и версии зависимостей определены в Cargo.lock. В сборку входят cosmic-protocols и cosmic-client-toolkit под [GPL-3.0-only](data/GPL-3.0-LICENSE.txt), а также libcosmic под [MPL-2.0](data/MPL-2.0-LICENSE.txt). Готовая сборка в целом предоставляется по GNU GPL v3. Это не меняет лицензии отдельных компонентов.

Архив с полными исходниками включает каталог vendor с кодом и лицензионными файлами зависимостей. В готовой сборке тексты уведомлений собраны в DEPENDENCIES.txt.

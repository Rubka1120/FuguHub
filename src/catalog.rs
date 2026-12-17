use std::sync::LazyLock;
pub const TABS: [&str; 4] = ["Буфер", "Эмодзи", "Каомодзи", "Символы"];
pub const LABELS: [&[&str]; 4] = [
    &[],
    &["◷", "😀", "👋", "🐱", "🍔", "🌍", "🎉", "💡", "🔣", "🏁"],
    &[
        "Недавние",
        "Приветствия",
        "Радость",
        "Любовь",
        "Грусть",
        "Злость",
        "Удивление",
        "Разное",
        "Заискивание",
        "Смущение",
        "Извинения",
        "Сомнение",
        "Милые",
        "Недовольство",
    ],
    &[
        "Недавние",
        "Пунктуация",
        "Валюты",
        "Латиница",
        "Геометрия",
        "Математика",
        "Прочие",
        "Греческие",
        "Стрелки",
    ],
];
pub const EMOJI: [&str; 10] = [
    "Недавние",
    "Смайлики",
    "Люди",
    "Животные",
    "Еда",
    "Путешествия",
    "Праздники",
    "Предметы",
    "Символы",
    "Флаги",
];
const TABS_EN: [&str; 4] = ["Clipboard", "Emoji", "Kaomoji", "Symbols"];
const KAOMOJI_EN: [&str; 14] = [
    "Recent",
    "Greetings",
    "Joy",
    "Love",
    "Sadness",
    "Anger",
    "Surprise",
    "Other",
    "Pleading",
    "Shyness",
    "Apologies",
    "Doubt",
    "Cute",
    "Annoyance",
];
const SYMBOLS_EN: [&str; 9] = [
    "Recent",
    "Punctuation",
    "Currencies",
    "Latin",
    "Geometry",
    "Math",
    "Other",
    "Greek",
    "Arrows",
];
const EMOJI_EN: [&str; 10] = [
    "Recent",
    "Smileys",
    "People",
    "Animals",
    "Food",
    "Travel",
    "Activities",
    "Objects",
    "Symbols",
    "Flags",
];
pub fn tabs() -> &'static [&'static str; 4] {
    if crate::lang::russian() {
        &TABS
    } else {
        &TABS_EN
    }
}
pub fn labels(tab: usize) -> &'static [&'static str] {
    match (crate::lang::russian(), tab) {
        (false, 2) => &KAOMOJI_EN,
        (false, 3) => &SYMBOLS_EN,
        _ => LABELS[tab],
    }
}
pub fn emoji_labels() -> &'static [&'static str; 10] {
    if crate::lang::russian() {
        &EMOJI
    } else {
        &EMOJI_EN
    }
}
fn norm(s: &str) -> String {
    s.to_lowercase().replace('ё', "е")
}
struct Symbol {
    group: usize,
    value: &'static str,
    index: String,
}
static SETS: LazyLock<[Vec<Symbol>; 4]> = LazyLock::new(|| {
    [
        "",
        include_str!("../data/picker-emoji.tsv"),
        include_str!("../data/picker-kaomoji.tsv"),
        include_str!("../data/picker-symbols.tsv"),
    ]
    .map(|s| {
        s.lines()
            .filter_map(|line| {
                let mut fields = line.split('\t');
                let group = fields.next()?.parse().ok()?;
                let value = fields.next()?;
                Some(Symbol {
                    group,
                    value,
                    index: norm(&line[line.find('\t')?..]),
                })
            })
            .collect()
    })
});
// Local additions stay outside the published catalog. Preserve order within each group.
static PERSONAL: LazyLock<String> = LazyLock::new(|| {
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")));
    dir.and_then(|p| std::fs::read_to_string(p.join("fuguhub/kaomoji.tsv")).ok())
        .unwrap_or_default()
});

fn kaomoji(group: usize, personal: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let local = personal.lines().filter_map(|line| {
        let mut fields = line.split('\t');
        let id = fields.next()?.parse::<usize>().ok()?;
        let face = fields.next()?;
        (id == group && !face.trim().is_empty()).then_some(face)
    });
    let standard = SETS[2].iter().filter(|s| s.group == group).map(|s| s.value);
    local
        .chain(standard)
        .filter(|face| seen.insert(*face))
        .map(str::to_owned)
        .collect()
}

pub fn find(tab: usize, group: usize, query: &str) -> Vec<String> {
    if tab == 2 && query.trim().is_empty() {
        return kaomoji(group, &PERSONAL);
    }
    let q = norm(query);
    let words: Vec<_> = q.split_whitespace().collect();
    SETS[tab]
        .iter()
        .filter(|s| {
            if tab == 1 && s.value.chars().any(tone) {
                return false;
            }
            if words.is_empty() {
                s.group == group
            } else {
                words.iter().all(|w| s.index.contains(w))
            }
        })
        .map(|s| s.value.to_owned())
        .collect()
}

fn tone(c: char) -> bool {
    ('🏻'..='🏿').contains(&c)
}
fn family(s: &str) -> String {
    let key: String = s.chars().filter(|&c| !tone(c) && c != '\u{fe0f}').collect();
    match key.as_str() {
        "🫱‍🫲" => "🤝",
        "🧑‍🐰‍🧑" => "👯",
        "👨‍🐰‍👨" => "👯‍♂",
        "👩‍🐰‍👩" => "👯‍♀",
        "🧑‍\u{1faef}‍🧑" => "🤼",
        "👨‍\u{1faef}‍👨" => "🤼‍♂",
        "👩‍\u{1faef}‍👩" => "🤼‍♀",
        "👩‍🤝‍👩" => "👭",
        "👩‍🤝‍👨" => "👫",
        "👨‍🤝‍👨" => "👬",
        "🧑‍❤‍💋‍🧑" => "💏",
        "🧑‍❤‍🧑" => "💑",
        _ => return key,
    }
    .into()
}
type Palette = Vec<&'static str>;
static TONES: LazyLock<std::collections::HashMap<&'static str, Palette>> = LazyLock::new(|| {
    let mut families = std::collections::HashMap::<String, Palette>::new();
    for s in &SETS[1] {
        let key = family(s.value);
        if !key.is_empty() {
            families.entry(key).or_default().push(s.value);
        }
    }
    let mut tones = std::collections::HashMap::new();
    for mut group in families.into_values().filter(|g| g.len() > 1) {
        group.sort_by_key(|s| {
            let mut cs = s.chars().filter(|&c| tone(c));
            let a = cs.next();
            (cs.any(|c| Some(c) != a), a)
        });
        for &s in &group {
            tones.insert(s, group.clone());
        }
    }
    tones
});
pub fn palette(s: &str) -> Option<&'static Palette> {
    TONES.get(s)
}
pub fn base(s: &str) -> &str {
    palette(s).map_or(s, |p| p[0])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unique_valid_groups() {
        for tab in 1..=3 {
            let mut seen = std::collections::HashSet::new();
            for s in &SETS[tab] {
                assert!((1..LABELS[tab].len()).contains(&s.group));
                // An expression can belong to several kaomoji categories.
                let scope = if tab == 2 { s.group } else { 0 };
                assert!(seen.insert((scope, s.value)), "{}", s.value);
            }
            for i in 1..LABELS[tab].len() {
                assert!(!find(tab, i, "").is_empty());
            }
        }
        assert_eq!(find(3, 1, "стрелка вправо")[0], "→");
        assert_eq!(find(3, 1, "рубль")[0], "₽");
        assert!(find(1, 1, "пальцы").iter().all(|v| !v.chars().any(tone)));
    }
    #[test]
    fn bilingual_search_and_labels() {
        assert_eq!(TABS_EN.len(), TABS.len());
        assert_eq!(SYMBOLS_EN.len(), LABELS[3].len());
        assert_eq!(KAOMOJI_EN.len(), LABELS[2].len());
        assert!(find(1, 1, "WAVING HAND").contains(&"👋".to_string()));
        assert!(find(1, 1, "машет рукой").contains(&"👋".to_string()));
        assert!(find(1, 1, "smile").contains(&"😀".to_string()));
    }
    #[test]
    fn personal_kaomoji_precede_builtins_without_duplicates() {
        let entries = kaomoji(12, "12\t>w<\n12\t:3\n13\t>_<\n12\t>w<\n12\t☆test☆");
        assert_eq!(&entries[..3], &[">w<", ":3", "☆test☆"]);
        assert_eq!(entries.iter().filter(|v| *v == ":3").count(), 1);
    }
    #[test]
    fn published_kaomoji_preserve_author_order_without_personal_file() {
        let originals = include_str!("../tools/kaomoji-rubka1120.tsv");
        let minimum = [67, 77, 63, 69, 65, 69, 77, 61, 60, 61, 68, 133, 129];
        for (i, count) in minimum.into_iter().enumerate() {
            let group = i + 1;
            let catalog = kaomoji(group, "");
            assert!(catalog.len() >= count);
            assert_eq!(catalog, kaomoji(group, originals));
        }
    }
    #[test]
    fn palettes() {
        for s in &SETS[1] {
            if s.value.chars().any(tone) && s.value.chars().count() > 1 {
                let p = palette(s.value).unwrap();
                assert!(!p[0].chars().any(tone), "{}", p[0]);
                assert!(matches!(p.len(), 6 | 26), "{}", p[0]);
            }
        }
        assert_eq!(base("👋🏿"), "👋");
        assert_eq!(palette("🤝").unwrap().len(), 26);
        assert!(find(1, 2, "").iter().all(|v| !v.chars().any(tone)));
    }
}

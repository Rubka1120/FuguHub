// Add the English search index without changing the existing Russian annotations.
use anyhow::{Result, ensure};
use std::{collections::HashMap, env, fmt::Write, fs};
fn main() -> Result<()> {
    let mut words = HashMap::<String, Vec<String>>::new();
    let args: Vec<_> = env::args().skip(1).collect();
    ensure!(
        args.len() == 2,
        "Pass CLDR en.xml files from annotations and annotationsDerived"
    );
    for path in args {
        let xml = fs::read_to_string(path)?;
        let doc = roxmltree::Document::parse_with_options(
            &xml,
            roxmltree::ParsingOptions {
                allow_dtd: true,
                ..Default::default()
            },
        )?;
        for node in doc.descendants().filter(|n| n.has_tag_name("annotation")) {
            if let (Some(key), Some(text)) = (node.attribute("cp"), node.text())
                && text.trim() != "↑↑↑"
            {
                let list = words.entry(key.replace('\u{fe0f}', "")).or_default();
                for token in text.split('|').map(str::trim) {
                    if !list.iter().any(|t| t == token) {
                        list.push(token.to_string());
                    }
                }
            }
        }
    }
    let file = "data/picker-emoji.tsv";
    let mut out = String::new();
    for line in fs::read_to_string(file)?.lines() {
        if line.starts_with('#') {
            writeln!(out, "{line}")?;
            continue;
        }
        let mut cols = line.split('\t');
        let (Some(id), Some(s), Some(ru)) = (cols.next(), cols.next(), cols.next()) else {
            anyhow::bail!("Malformed row")
        };
        let key = s.replace('\u{fe0f}', "");
        let en = words.get(&key).map(|w| w.join(" | ")).unwrap_or_default();
        ensure!(!en.is_empty(), "Missing English annotation for {s}");
        writeln!(out, "{id}\t{s}\t{ru}\t{en}")?;
    }
    fs::write(file, out)?;
    Ok(())
}

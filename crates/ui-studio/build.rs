//! Compile the bundled WebOS manual ahead of time so opening Help does no Markdown parsing.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

const DOCUMENTS: &[(&str, &str)] = &[
    ("user-guide.md", "User guide"),
    ("troubleshooting.md", "Troubleshooting"),
    ("contributing/knowledge/automation-modes.md", "Automation modes"),
    ("design/language/README.md", "Design language"),
];

#[derive(Default)]
struct Section {
    name: String,
    text: String,
    links: Vec<(String, String)>,
}

fn main() -> io::Result<()> {
    let dir = std::env::var_os("OUT_DIR").ok_or_else(|| io::Error::other("missing Cargo output directory"))?;
    let mut out = io::BufWriter::new(File::create(Path::new(&dir).join("webos_manual.rs"))?);
    writeln!(out, "&[")?;
    for &(path, title) in DOCUMENTS {
        let source = Path::new("../../docs").join(path);
        println!("cargo:rerun-if-changed={}", source.display());
        writeln!(out, "Document {{ path: {path:?}, title: {title:?}, sections: &[")?;
        for section in sections(path, &std::fs::read_to_string(source)?) {
            let name = &section.name;
            let text = section.text.trim();
            let anchor: String = name
                .to_lowercase()
                .chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
                .map(|c| if c == ' ' { '-' } else { c })
                .collect();
            writeln!(out, "Section {{ name: {name:?}, anchor: {anchor:?}, text: {text:?}, links: &{:?} }},", section.links)?;
        }
        writeln!(out, "] }},")?;
    }
    writeln!(out, "]")?;
    out.flush()
}

/// Resolve links against the document containing them. Only bundled files have link controls.
fn local_link(path: &str, href: &str) -> Option<String> {
    let (file, fragment) = href.split_once('#').unwrap_or((href, ""));
    let mut parts: Vec<_> = path.split('/').collect();
    if !file.is_empty() {
        parts.pop();
        for part in file.split('/') {
            match part {
                ".." => {
                    parts.pop()?;
                }
                "." => {}
                _ => parts.push(part),
            }
        }
    }
    let page = parts.join("/");
    DOCUMENTS.iter().any(|&(path, _)| path == page).then(|| if fragment.is_empty() { page } else { format!("{page}#{fragment}") })
}

fn sections(path: &str, markdown: &str) -> Vec<Section> {
    let mut result = Vec::new();
    let mut heading = false;
    let mut standalone_only = false;
    let mut link = None;
    for event in Parser::new_ext(markdown, Options::ENABLE_TABLES) {
        if let Event::Html(marker) = &event {
            match marker.trim() {
                "<!-- standalone-only -->" => standalone_only = true,
                "<!-- /standalone-only -->" => standalone_only = false,
                _ => {}
            }
        }
        if standalone_only {
            continue;
        }
        if matches!(event, Event::Start(Tag::Heading { .. })) {
            result.push(Section::default());
            heading = true;
            continue;
        }
        let Some(section) = result.last_mut() else { continue };
        let text = if heading { &mut section.name } else { &mut section.text };
        match event {
            Event::Text(s) | Event::Code(s) => {
                let label = s.trim();
                if !(label.starts_with("https://") || label.starts_with("http://")) || label.contains(char::is_whitespace) {
                    text.push_str(&s);
                }
            }
            Event::Start(Tag::Link { dest_url, .. }) => link = local_link(path, &dest_url).map(|target| (target, text.len())),
            Event::End(TagEnd::Link) => {
                if let Some((target, start)) = link.take() {
                    let item = (text[start..].to_owned(), target);
                    if !item.0.is_empty() && !section.links.contains(&item) {
                        section.links.push(item);
                    }
                }
            }
            Event::End(TagEnd::Heading(_)) => heading = false,
            Event::SoftBreak => text.push(' '),
            Event::HardBreak | Event::End(TagEnd::Item | TagEnd::TableRow | TagEnd::TableHead) => text.push('\n'),
            Event::End(TagEnd::Paragraph | TagEnd::CodeBlock | TagEnd::List(_) | TagEnd::Table) | Event::Rule => text.push_str("\n\n"),
            Event::Start(Tag::Item) => text.push_str("• "),
            Event::End(TagEnd::TableCell) => text.push_str("  "),
            _ => {}
        }
    }
    result.retain(|section| !section.text.trim().is_empty());
    result
}

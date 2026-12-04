//! The WebOS Info panel reads the same manual pages as standalone Transit, inside the studio.

struct Document {
    path: &'static str,
    title: &'static str,
    sections: &'static [Section],
}

struct Section {
    name: &'static str,
    anchor: &'static str,
    text: &'static str,
    links: &'static [(&'static str, &'static str)],
}

const DOCUMENTS: &[Document] = include!(concat!(env!("OUT_DIR"), "/webos_manual.rs"));

/// The originating dialog can read a raw Enter, Escape or clipboard event before the reader is
/// painted. Only the top dialog receives keyboard input. Pointer and engine processing continue.
pub(crate) struct ReaderKeys {
    events: Vec<egui::Event>,
    raw: Vec<egui::Event>,
    down: Vec<egui::Key>,
    modifiers: egui::Modifiers,
}

impl ReaderKeys {
    pub(super) fn take(ctx: &egui::Context) -> Self {
        fn keyboard(event: &mut egui::Event) -> bool {
            use egui::Event::*;
            matches!(event, Key { .. } | ModifiersChanged(_) | Text(_) | Ime(_) | Cut | Copy | Paste(_))
        }
        ctx.input_mut(|input| Self {
            events: input.events.extract_if(.., keyboard).collect(),
            raw: input.raw.events.extract_if(.., keyboard).collect(),
            down: input.keys_down.drain().collect(),
            modifiers: std::mem::take(&mut input.modifiers),
        })
    }

    pub(crate) fn restore(self, ctx: &egui::Context) {
        ctx.input_mut(|input| {
            input.events.extend(self.events);
            input.raw.events.extend(self.raw);
            input.keys_down.extend(self.down);
            input.modifiers = self.modifiers;
        });
    }
}

pub(super) struct Reader {
    document: &'static Document,
    selected: Option<usize>,
}

impl Reader {
    /// A page link opens its contents. An anchored link goes straight to the named section.
    pub(super) fn open(link: &str) -> Option<Self> {
        let (path, anchor) = link.split_once('#').map_or((link, None), |(path, anchor)| (path, Some(anchor)));
        let document = DOCUMENTS.iter().find(|doc| doc.path == path)?;
        let selected = match anchor {
            Some(anchor) => Some(document.sections.iter().position(|section| section.anchor == anchor)?),
            None => None,
        };
        Some(Self { document, selected })
    }

    pub(super) fn show(&mut self, ctx: &egui::Context) -> bool {
        let id = egui::Id::new("transit_help");
        ctx.move_to_top(egui::LayerId::new(egui::Order::Foreground, id));
        let height = (ctx.content_rect().height() - 150.0).clamp(60.0, 430.0);
        let mut destination = None;
        let response = egui::Modal::new(id).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 50.0).clamp(90.0, 620.0));
            ui.horizontal(|ui| {
                ui.heading("Transit Help");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        ui.close();
                    }
                });
            });
            ui.strong(self.document.title);
            if let Some(index) = self.selected {
                let section = &self.document.sections[index];
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Contents").clicked() {
                        self.selected = None;
                    }
                    ui.strong(section.name);
                });
                ui.separator();
                egui::ScrollArea::vertical().max_height(height).id_salt(("manual_text", self.document.path, index)).show(ui, |ui| {
                    ui.label(section.text);
                    for &(label, link) in section.links {
                        if let Some(topic) = Self::open(link)
                            && ui.link(label).clicked()
                        {
                            destination = Some(topic);
                        }
                    }
                });
            } else {
                ui.label("Contents");
                ui.separator();
                egui::ScrollArea::vertical().max_height(height).id_salt(("manual_contents", self.document.path)).show(ui, |ui| {
                    for (index, section) in self.document.sections.iter().enumerate() {
                        if ui.link(section.name).clicked() {
                            self.selected = Some(index);
                        }
                    }
                });
            }
        });
        if let Some(topic) = destination {
            *self = topic;
        }
        !response.should_close()
    }
}

#[cfg(test)]
mod tests {
    use super::{DOCUMENTS, Reader};
    use crate::help::{Id, entry};
    use std::collections::BTreeSet;

    #[test]
    fn every_catalog_document_and_anchor_has_readable_local_help() {
        let links: BTreeSet<_> = Id::ALL.iter().filter_map(|&id| entry(id)?.link.as_deref()).collect();
        assert!(!links.is_empty());
        for link in links {
            let reader = Reader::open(link).unwrap_or_else(|| panic!("missing local help for {link}"));
            assert_eq!(reader.selected.map(|index| reader.document.sections[index].anchor), link.split_once('#').map(|(_, anchor)| anchor));
        }
        for doc in DOCUMENTS {
            assert!(!doc.sections.is_empty());
            for section in doc.sections {
                assert!(!section.text.is_empty());
                assert!(!section.text.contains("Report problems at .") && !section.text.contains("install any 0.7 release from the link"));
            }
        }
    }

    #[test]
    fn troubleshooting_can_open_the_user_guides_multicore_section() {
        let page = Reader::open("troubleshooting.md").unwrap();
        let target = page.document.sections.iter().flat_map(|section| section.links).find(|(label, _)| *label == "eligibility").unwrap().1;
        let next = Reader::open(target).unwrap();
        assert_eq!(next.document.title, "User guide");
        assert_eq!(next.document.sections[next.selected.unwrap()].name, "Multicore mixer render");
    }
}

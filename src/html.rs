//! Dall'HTML prodotto da LibreOffice al modello intermedio.

use std::collections::HashMap;

use scraper::{ElementRef, Html, Node, Selector};

use crate::css::{Computed, Stylesheet, has_class};
use crate::model::{Atom, Document, Item, Kind, Marker, Paragraph};

pub fn parse(source: &str) -> Document {
    let html = Html::parse_document(source);
    let mut sheet = Stylesheet::default();
    let style_selector = Selector::parse("style").expect("selettore valido");
    for style in html.select(&style_selector) {
        sheet.add(&style.text().collect::<String>());
    }

    let body_selector = Selector::parse("body").expect("selettore valido");
    let Some(body) = html.select(&body_selector).next() else {
        return Document::default();
    };

    // I testi delle note stanno in fondo al documento: vanno individuati prima,
    // per poterli collegare quando si incontra il richiamo.
    let div_selector = Selector::parse("div[id]").expect("selettore valido");
    let note_bodies = html
        .select(&div_selector)
        .filter_map(|div| {
            let id = div.value().attr("id")?;
            is_note_id(id).then(|| (id.to_string(), div))
        })
        .collect();

    let mut reader = Reader {
        sheet,
        note_bodies,
        document: Document::default(),
        numbering: Vec::new(),
    };
    let root = reader.sheet.compute(body, &Computed::default());
    reader.blocks(body, &root);
    reader.document
}

fn is_note_id(id: &str) -> bool {
    ["sdfootnote", "sdendnote"].iter().any(|prefix| {
        id.strip_prefix(prefix)
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// Vero per i link del tipo `#sdfootnote1anc`.
fn is_note_backlink(href: &str) -> bool {
    href.strip_prefix('#')
        .and_then(|h| h.strip_suffix("anc"))
        .is_some_and(is_note_id)
}

fn is_block(name: &str) -> bool {
    matches!(
        name,
        "p" | "div"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "ul"
            | "ol"
            | "table"
            | "blockquote"
            | "center"
            | "pre"
            | "dl"
            | "dt"
            | "dd"
    )
}

/// Stato della numerazione di un livello di elenco.
#[derive(Clone, Copy, Default)]
struct Numbering {
    last: u32,
    /// L'ultimo `<ol>` aveva una sola voce.
    single: bool,
}

struct Reader<'a> {
    sheet: Stylesheet,
    note_bodies: HashMap<String, ElementRef<'a>>,
    document: Document,
    numbering: Vec<Numbering>,
}

impl<'a> Reader<'a> {
    /// Legge il contenuto di un contenitore (body, div, ecc.).
    fn blocks(&mut self, element: ElementRef<'a>, style: &Computed) {
        // Testo e tag in linea sciolti formano un paragrafo implicito.
        let mut loose = Vec::new();
        for child in element.children() {
            match child.value() {
                Node::Text(text) => push_text(&mut loose, text, style),
                Node::Element(_) => {
                    let child = ElementRef::wrap(child).expect("è un elemento");
                    if is_block(child.value().name()) {
                        self.flush(&mut loose, style);
                        self.block(child, style);
                    } else {
                        self.inline(child, style, &mut loose);
                    }
                }
                _ => {}
            }
        }
        self.flush(&mut loose, style);
    }

    fn flush(&mut self, atoms: &mut Vec<Atom>, style: &Computed) {
        let atoms = std::mem::take(atoms);
        if atoms.iter().any(|a| !a.is_space()) {
            self.document.items.push(Item::Paragraph(Paragraph {
                atoms,
                align: style.align,
                margin_left: style.indent,
                ..Paragraph::default()
            }));
        }
    }

    fn block(&mut self, element: ElementRef<'a>, parent: &Computed) {
        let value = element.value();
        let name = value.name();
        if value.attr("id").is_some_and(is_note_id) {
            return;
        }
        // Intestazioni e piè di pagina non fanno parte del testo.
        if name == "div"
            && value
                .attr("title")
                .is_some_and(|t| t.eq_ignore_ascii_case("header") || t.eq_ignore_ascii_case("footer"))
        {
            return;
        }
        let style = self.sheet.compute(element, parent);
        match name {
            "p" | "pre" | "dt" | "dd" => {
                let paragraph = self.paragraph(element, &style);
                self.document.items.push(Item::Paragraph(paragraph));
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let level = name.as_bytes()[1] - b'0';
                let paragraph = self.paragraph(element, &style);
                self.numbering.clear();
                self.document.items.push(Item::Heading { level, paragraph });
            }
            "ul" | "ol" => self.list(element, &style, 0),
            "table" => {
                let mut rows = Vec::new();
                self.rows(element, &style, &mut rows);
                self.document.items.push(Item::Table(rows));
            }
            _ => self.blocks(element, &style),
        }
    }

    fn paragraph(&mut self, element: ElementRef<'a>, style: &Computed) -> Paragraph {
        let mut atoms = Vec::new();
        self.children_inline(element, style, &mut atoms);
        Paragraph {
            atoms,
            align: style.align,
            margin_top: style.margin_top,
            margin_bottom: style.margin_bottom,
            margin_left: style.indent + style.margin_left,
        }
    }

    fn children_inline(&mut self, element: ElementRef<'a>, style: &Computed, out: &mut Vec<Atom>) {
        for child in element.children() {
            match child.value() {
                Node::Text(text) => push_text(out, text, style),
                Node::Element(_) => {
                    let child = ElementRef::wrap(child).expect("è un elemento");
                    self.inline(child, style, out);
                }
                _ => {}
            }
        }
    }

    fn inline(&mut self, element: ElementRef<'a>, parent: &Computed, out: &mut Vec<Atom>) {
        let value = element.value();
        let name = value.name();
        match name {
            "br" => out.push(Atom {
                kind: Kind::Break,
                format: parent.format.clone(),
            }),
            "img" => {
                if let Some(src) = value.attr("src") {
                    out.push(Atom {
                        kind: Kind::Image {
                            src: src.to_string(),
                            alt: value.attr("alt").unwrap_or("").to_string(),
                        },
                        format: parent.format.clone(),
                    });
                }
            }
            "style" | "script" => {}
            "a" if has_class(element, "sdfootnoteanc") || has_class(element, "sdendnoteanc") => {
                let id = value
                    .attr("href")
                    .unwrap_or("")
                    .trim_start_matches('#')
                    .trim_end_matches("sym");
                if let Some(body) = self.note_bodies.get(id).copied() {
                    let number = self.note(body);
                    out.push(Atom {
                        kind: Kind::Note(number),
                        format: parent.format.clone(),
                    });
                }
            }
            // Il numero ripetuto all'inizio del testo della nota, con il link che
            // riporta al richiamo. La classe varia (es. `sdfootnotesym-western`),
            // la destinazione no.
            "a" if value.attr("href").is_some_and(is_note_backlink)
                || has_class(element, "sdfootnotesym")
                || has_class(element, "sdendnotesym") => {}
            _ => {
                let mut style = self.sheet.compute(element, parent);
                if name == "a"
                    && let Some(href) = value.attr("href")
                    && !href.is_empty()
                {
                    style.format.link = Some(href.to_string());
                }
                // Blocchi annidati in un paragrafo (o in una nota) diventano righe.
                if is_block(name) && !out.is_empty() {
                    out.push(Atom {
                        kind: Kind::Break,
                        format: style.format.clone(),
                    });
                }
                self.children_inline(element, &style, out);
            }
        }
    }

    /// Legge il testo di una nota e restituisce il suo numero progressivo.
    fn note(&mut self, body: ElementRef<'a>) -> usize {
        let index = self.document.notes.len();
        self.document.notes.push(Vec::new());
        let style = self.sheet.compute(body, &Computed::default());
        let mut atoms = Vec::new();
        self.children_inline(body, &style, &mut atoms);
        self.document.notes[index] = atoms;
        index + 1
    }

    fn list(&mut self, element: ElementRef<'a>, style: &Computed, level: usize) {
        let ordered = element.value().name() == "ol";
        let count = element
            .children()
            .filter_map(ElementRef::wrap)
            .filter(|c| c.value().name() == "li")
            .count();
        let mut number = 1;
        if ordered {
            if self.numbering.len() <= level {
                self.numbering.resize(level + 1, Numbering::default());
            }
            let previous = self.numbering[level];
            let start = element
                .value()
                .attr("start")
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(1);
            number = if start > 1 {
                start
            } else if count == 1 && previous.single {
                // LibreOffice spezza l'elenco in tanti `<ol>` che ripartono da 1.
                previous.last + 1
            } else {
                1
            };
        }

        for child in element.children().filter_map(ElementRef::wrap) {
            let child_style = self.sheet.compute(child, style);
            match child.value().name() {
                "li" => {
                    let marker = if ordered {
                        Marker::Number(number)
                    } else {
                        Marker::Bullet
                    };
                    self.list_item(child, &child_style, level, marker);
                    if ordered {
                        self.numbering[level] = Numbering {
                            last: number,
                            single: count == 1,
                        };
                        number += 1;
                    }
                }
                "ul" | "ol" => self.list(child, &child_style, level + 1),
                _ => {}
            }
        }
    }

    fn list_item(&mut self, li: ElementRef<'a>, style: &Computed, level: usize, marker: Marker) {
        let mut marker = marker;
        let mut loose = Vec::new();
        for child in li.children() {
            match child.value() {
                Node::Text(text) => push_text(&mut loose, text, style),
                Node::Element(_) => {
                    let child = ElementRef::wrap(child).expect("è un elemento");
                    let name = child.value().name();
                    if !is_block(name) {
                        self.inline(child, style, &mut loose);
                        continue;
                    }
                    self.flush_item(&mut loose, style, level, &mut marker);
                    let child_style = self.sheet.compute(child, style);
                    if matches!(name, "ul" | "ol") {
                        self.list(child, &child_style, level + 1);
                    } else {
                        let mut atoms = Vec::new();
                        self.children_inline(child, &child_style, &mut atoms);
                        self.flush_item(&mut atoms, &child_style, level, &mut marker);
                    }
                }
                _ => {}
            }
        }
        self.flush_item(&mut loose, style, level, &mut marker);
    }

    fn flush_item(
        &mut self,
        atoms: &mut Vec<Atom>,
        style: &Computed,
        level: usize,
        marker: &mut Marker,
    ) {
        let atoms = std::mem::take(atoms);
        if atoms.iter().all(Atom::is_space) {
            return;
        }
        self.document.items.push(Item::ListItem {
            level,
            marker: *marker,
            paragraph: Paragraph {
                atoms,
                align: style.align,
                ..Paragraph::default()
            },
        });
        *marker = Marker::Continuation;
    }

    fn rows(&mut self, element: ElementRef<'a>, style: &Computed, rows: &mut Vec<Vec<Vec<Atom>>>) {
        for child in element.children().filter_map(ElementRef::wrap) {
            let child_style = self.sheet.compute(child, style);
            match child.value().name() {
                "thead" | "tbody" | "tfoot" => self.rows(child, &child_style, rows),
                "tr" => {
                    let mut row = Vec::new();
                    for cell in child.children().filter_map(ElementRef::wrap) {
                        if matches!(cell.value().name(), "td" | "th") {
                            let cell_style = self.sheet.compute(cell, &child_style);
                            let mut atoms = Vec::new();
                            self.children_inline(cell, &cell_style, &mut atoms);
                            row.push(atoms);
                        }
                    }
                    rows.push(row);
                }
                _ => {}
            }
        }
    }
}

/// Aggiunge un nodo di testo; gli spazi del sorgente HTML (a capo compresi)
/// diventano spazi semplici, quelli unificatori restano.
fn push_text(out: &mut Vec<Atom>, text: &str, style: &Computed) {
    out.extend(text.chars().map(|c| Atom {
        kind: Kind::Char(if c.is_ascii_whitespace() { ' ' } else { c }),
        format: style.format.clone(),
    }));
}

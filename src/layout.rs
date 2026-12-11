//! Stili di paragrafo e blocchi: classificazione e composizione del Markdown.

use crate::css::BASE_SIZE;
use crate::inline::{ImagePaths, Options, predominant, render, slug};
use crate::model::{Align, Atom, Document, Item, Kind, Marker, Paragraph};
use crate::typography;

/// Lunghezza sotto la quale un paragrafo o una riga si considera breve.
const SHORT: usize = 100;
/// Quota di testo in corsivo oltre la quale un paragrafo è "in gran parte corsivo".
const MOSTLY_ITALIC: f32 = 0.7;
/// Parole che fanno di un paragrafo isolato un titolo.
const TITLE_WORDS: [&str; 7] = [
    "capitolo",
    "introduzione",
    "prefazione",
    "postfazione",
    "ringraziamenti",
    "prologo",
    "epilogo",
];
/// Parole che assegnano a un titolo h1 la classe `.peritesto`.
const PERITEXT_WORDS: [&str; 4] = [
    "introduzione",
    "prefazione",
    "postfazione",
    "ringraziamenti",
];

/// Caratteristiche prevalenti del documento, usate come termine di paragone.
struct Normal {
    font: String,
    margin_left: f32,
}

/// Come va trattato un elemento del documento.
#[derive(Debug, Clone, PartialEq)]
enum Class {
    Blank,
    Plain,
    Heading(u8),
    Separator,
    /// Segnaposto `IMMAGINE ...`, con il percorso da scrivere.
    Placeholder(String),
    /// In corsivo per intero o in gran parte: la classe finale dipende dal
    /// gruppo di paragrafi consecutivi.
    Italic,
    Dedication,
    Block(String),
    List,
    Table,
}

/// Porzione di Markdown con le righe vuote che richiede attorno.
struct Chunk {
    space_before: bool,
    space_after: bool,
    content: Content,
}

enum Content {
    Lines(Vec<String>),
    /// Blocco con classe; le righe vuote interne sono stringhe vuote.
    Block { class: String, lines: Vec<String> },
}

pub fn compose(mut document: Document, images: &ImagePaths) -> String {
    for item in &mut document.items {
        match item {
            Item::Paragraph(p) => typography::clean(&mut p.atoms),
            Item::Heading { paragraph, .. } | Item::ListItem { paragraph, .. } => {
                typography::clean(&mut paragraph.atoms)
            }
            Item::Table(rows) => rows.iter_mut().flatten().for_each(typography::clean),
        }
    }
    document.notes.iter_mut().for_each(typography::clean);

    let normal = normal(&document.items);
    let items = &document.items;
    let mut classes: Vec<Class> = items.iter().map(|i| classify(i, &normal)).collect();

    // Spaziatura: riga vuota effettiva o margine di almeno 1 em.
    let before: Vec<bool> = (0..items.len())
        .map(|i| {
            margin_top(&items[i]) >= BASE_SIZE
                || i > 0
                    && (classes[i - 1] == Class::Blank || margin_bottom(&items[i - 1]) >= BASE_SIZE)
        })
        .collect();
    let after: Vec<bool> = (0..items.len())
        .map(|i| {
            margin_bottom(&items[i]) >= BASE_SIZE
                || i + 1 < items.len()
                    && (classes[i + 1] == Class::Blank || margin_top(&items[i + 1]) >= BASE_SIZE)
        })
        .collect();

    // Paragrafi isolati, tutti in grassetto o brevi con una parola da titolo:
    // sono h1, e quindi restano fuori dai blocchi.
    for i in 0..items.len() {
        if let Item::Paragraph(p) = &items[i]
            && classes[i] != Class::Blank
            && !matches!(classes[i], Class::Separator | Class::Placeholder(_))
            && (before[i] || after[i])
            && (all_text(&p.atoms, |a| a.format.bold)
                || p.atoms.len() < SHORT && has_word(&p.atoms, &TITLE_WORDS))
        {
            classes[i] = Class::Heading(1);
        }
    }

    // Gruppi di paragrafi consecutivi in corsivo.
    let mut i = 0;
    while i < items.len() {
        if classes[i] != Class::Italic {
            i += 1;
            continue;
        }
        let mut end = i + 1;
        while end < items.len() && classes[end] == Class::Italic && !before[end] {
            end += 1;
        }
        let paragraphs: Vec<&Paragraph> = items[i..end]
            .iter()
            .filter_map(|item| match item {
                Item::Paragraph(p) => Some(p),
                _ => None,
            })
            .collect();
        let all_italic = paragraphs
            .iter()
            .all(|p| all_text(&p.atoms, |a| a.format.italic));
        let short_lines = paragraphs.iter().all(|p| {
            p.atoms
                .split(|a| a.kind == Kind::Break)
                .all(|line| line.len() < SHORT)
        });
        let isolated = (i == 0 || before[i]) && (end == items.len() || after[end - 1]);
        let class = if all_italic && short_lines {
            if end - i == 1 && isolated {
                Class::Dedication
            } else {
                Class::Block("poesia".into())
            }
        } else {
            Class::Block("corsivo".into())
        };
        classes[i..end].fill(class);
        i = end;
    }

    let mut chunks: Vec<Chunk> = Vec::new();
    // È passata una riga vuota dall'ultimo blocco.
    let mut blank = false;
    for (i, item) in items.iter().enumerate() {
        if classes[i] == Class::Blank {
            blank = true;
            continue;
        }
        let spaced = blank || before[i];
        let mut chunk = chunk(item, &classes[i], images);
        chunk.space_before |= spaced;
        chunk.space_after |= after[i];
        blank = false;

        match (chunks.last_mut(), &mut chunk.content) {
            // Blocchi della stessa classe, anche separati da righe vuote, si uniscono.
            (
                Some(Chunk {
                    content: Content::Block { class, lines },
                    space_after,
                    ..
                }),
                Content::Block {
                    class: new_class,
                    lines: new_lines,
                },
            ) if class == new_class => {
                if spaced {
                    lines.push(String::new());
                }
                lines.append(new_lines);
                *space_after = true;
            }
            _ => chunks.push(chunk),
        }
    }

    let mut out = String::new();
    let mut space = false;
    for chunk in chunks {
        if !out.is_empty() && (space || chunk.space_before) {
            out.push('\n');
        }
        space = chunk.space_after;
        match chunk.content {
            Content::Lines(lines) => {
                for line in lines {
                    out.push_str(&line);
                    out.push('\n');
                }
            }
            Content::Block { class, lines } => {
                out.push_str(&format!("{{ .{class}\n"));
                for line in lines {
                    out.push_str(&line);
                    out.push('\n');
                }
                out.push_str("}\n");
            }
        }
    }

    if !document.notes.is_empty() {
        out.push('\n');
        for (i, atoms) in document.notes.iter().enumerate() {
            let text = render(atoms, Options::default(), images);
            let text: Vec<&str> = text.lines().filter(|l| !l.is_empty()).collect();
            out.push_str(&format!("[^{}]: {}\n", i + 1, text.join("¶¶")));
        }
    }
    out
}

fn chunk(item: &Item, class: &Class, images: &ImagePaths) -> Chunk {
    let lines = |p: &Paragraph, options| -> Vec<String> {
        render(&p.atoms, options, images)
            .lines()
            .map(str::to_string)
            .collect()
    };
    let spaced = |content| Chunk {
        space_before: true,
        space_after: true,
        content,
    };
    let tight = |content| Chunk {
        space_before: false,
        space_after: false,
        content,
    };

    match (item, class) {
        (Item::Table(rows), _) => spaced(Content::Lines(table(rows, images))),
        (
            Item::ListItem {
                level,
                marker,
                paragraph,
            },
            _,
        ) => {
            let indent = "    ".repeat(*level);
            let marker = match marker {
                Marker::Bullet => "* ".to_string(),
                Marker::Number(n) => format!("{n}) "),
                Marker::Continuation => "    ".to_string(),
            };
            let continuation = format!("\n{indent}    ");
            let text = lines(paragraph, Options::default()).join(&continuation);
            tight(Content::Lines(vec![format!("{indent}{marker}{text}")]))
        }
        (Item::Heading { paragraph, .. } | Item::Paragraph(paragraph), Class::Heading(level)) => {
            let options = Options {
                no_bold: true,
                no_size_font: true,
                ..Options::default()
            };
            let text = lines(paragraph, options).join(" ");
            let mut suffix = String::new();
            if has_word(&paragraph.atoms, &["parte"]) {
                suffix.push_str(" .parte");
            }
            if *level == 1 && has_word(&paragraph.atoms, &PERITEXT_WORDS) {
                suffix.push_str(" .peritesto");
            }
            spaced(Content::Lines(vec![format!(
                "{} {text}{suffix}",
                "#".repeat(usize::from(*level))
            )]))
        }
        (_, Class::Separator) => spaced(Content::Lines(vec!["***".into()])),
        (_, Class::Placeholder(path)) => tight(Content::Lines(vec![path.clone()])),
        (Item::Paragraph(p), Class::Dedication) => {
            let options = Options {
                no_italic: true,
                ..Options::default()
            };
            spaced(Content::Lines(
                lines(p, options)
                    .into_iter()
                    .map(|l| format!("@ {l}"))
                    .collect(),
            ))
        }
        (Item::Paragraph(p), Class::Block(name)) => {
            let options = Options {
                no_italic: name == "poesia",
                invert_italic: name == "corsivo",
                // Il font del blocco è già indicato dalla classe.
                ..Options::default()
            };
            spaced(Content::Block {
                class: name.clone(),
                lines: lines(p, options),
            })
        }
        (Item::Paragraph(p) | Item::Heading { paragraph: p, .. }, _) => {
            tight(Content::Lines(lines(p, Options::default())))
        }
    }
}

fn table(rows: &[Vec<Vec<Atom>>], images: &ImagePaths) -> Vec<String> {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let options = Options {
        table: true,
        ..Options::default()
    };
    let mut out = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let mut line = String::from("|");
        for column in 0..columns {
            let cell = row
                .get(column)
                .map(|atoms| render(atoms, options, images).replace('\n', "<br>"))
                .unwrap_or_default();
            line.push_str(&format!(" {cell} |"));
        }
        out.push(line);
        if i == 0 {
            out.push(format!("|{}", " --- |".repeat(columns)));
        }
    }
    out
}

fn normal(items: &[Item]) -> Normal {
    let paragraphs = || {
        items.iter().filter_map(|item| match item {
            Item::Paragraph(p) => Some(p),
            _ => None,
        })
    };
    let font = predominant(paragraphs().flat_map(|p| &p.atoms), |a| slug(&a.format.font))
        .unwrap_or_default();
    // Il rientro normale è quello con più testo.
    let mut margins: Vec<(i32, usize)> = Vec::new();
    for p in paragraphs() {
        let key = p.margin_left.round() as i32;
        match margins.iter_mut().find(|(m, _)| *m == key) {
            Some((_, n)) => *n += p.atoms.len(),
            None => margins.push((key, p.atoms.len())),
        }
    }
    let margin_left = margins
        .iter()
        .max_by_key(|(_, n)| *n)
        .map_or(0.0, |(m, _)| *m as f32);
    Normal { font, margin_left }
}

fn classify(item: &Item, normal: &Normal) -> Class {
    let p = match item {
        Item::Heading { level, paragraph } => {
            return if paragraph.atoms.is_empty() {
                Class::Blank
            } else {
                Class::Heading(*level)
            };
        }
        Item::ListItem { .. } => return Class::List,
        Item::Table(_) => return Class::Table,
        Item::Paragraph(p) => p,
    };
    if p.atoms.is_empty() {
        return Class::Blank;
    }
    let visible: Vec<&Atom> = p
        .atoms
        .iter()
        .filter(|a| !a.is_space() && a.kind != Kind::Break)
        .collect();
    if visible.iter().all(|a| a.char() == Some('*')) {
        return Class::Separator;
    }
    if let Some(path) = placeholder(&p.atoms) {
        return Class::Placeholder(path);
    }
    // Un paragrafo di sole immagini non prende classi.
    if visible.iter().all(|a| matches!(a.kind, Kind::Image { .. })) {
        return Class::Plain;
    }
    let block = |name: &str| Class::Block(name.to_string());
    match p.align {
        Align::Right => return block("epigrafe"),
        Align::Center => {
            let capitals = all_text(&p.atoms, |a| {
                a.format.small_caps || a.char().is_some_and(|c| !c.is_lowercase())
            });
            return block(if capitals { "cartello" } else { "centrato" });
        }
        _ => {}
    }
    if p.margin_left - normal.margin_left >= BASE_SIZE - 0.5 {
        return block("citazione");
    }
    if italic_share(&p.atoms) >= MOSTLY_ITALIC {
        return Class::Italic;
    }
    if let Some(font) = predominant(p.atoms.iter(), |a| slug(&a.format.font))
        && !font.is_empty()
        && !normal.font.is_empty()
        && font != normal.font
    {
        return block(&format!("SND-font-{font}"));
    }
    Class::Plain
}

/// `IMMAGINE 3` → `/immagine-3.jpg`, `IMMAGINE mappa.png` → `/mappa.png`.
/// Il paragrafo non deve contenere altro; le parentesi sono facoltative.
fn placeholder(atoms: &[Atom]) -> Option<String> {
    let text: String = atoms.iter().map(Atom::char).collect::<Option<_>>()?;
    let rest = text.strip_prefix("IMMAGINE")?;
    if !rest.starts_with(|c: char| c.is_whitespace() || c == '(') {
        return None;
    }
    let rest = rest.trim();
    let name = rest
        .strip_prefix('(')
        .and_then(|r| r.strip_suffix(')'))
        .unwrap_or(rest)
        .trim();
    if !name.is_empty() && name.chars().all(|c| c.is_ascii_digit()) {
        return Some(format!("/immagine-{name}.jpg"));
    }
    // Un nome di file si riconosce dall'estensione.
    let (stem, extension) = name.rsplit_once('.')?;
    let known = ["jpg", "jpeg", "png", "gif", "svg", "webp", "tif", "tiff"];
    (!stem.is_empty() && known.contains(&extension.to_lowercase().as_str()))
        .then(|| format!("/{name}"))
}

fn letters(atoms: &[Atom]) -> impl Iterator<Item = &Atom> {
    atoms
        .iter()
        .filter(|a| a.char().is_some_and(char::is_alphanumeric))
}

/// Vero se c'è del testo e tutte le lettere e cifre soddisfano la condizione.
fn all_text(atoms: &[Atom], condition: impl Fn(&Atom) -> bool) -> bool {
    letters(atoms).next().is_some() && letters(atoms).all(condition)
}

fn italic_share(atoms: &[Atom]) -> f32 {
    let total = letters(atoms).count();
    if total == 0 {
        return 0.0;
    }
    letters(atoms).filter(|a| a.format.italic).count() as f32 / total as f32
}

/// Vero se il testo contiene una delle parole (intere, senza badare alle maiuscole).
fn has_word(atoms: &[Atom], words: &[&str]) -> bool {
    let text: String = atoms.iter().map(|a| a.char().unwrap_or(' ')).collect();
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| words.contains(&word))
}

fn margin_top(item: &Item) -> f32 {
    match item {
        Item::Paragraph(p) => p.margin_top,
        _ => 0.0,
    }
}

fn margin_bottom(item: &Item) -> f32 {
    match item {
        Item::Paragraph(p) => p.margin_bottom,
        _ => 0.0,
    }
}

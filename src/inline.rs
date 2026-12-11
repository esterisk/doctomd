//! Stili di carattere: dal testo formattato alle marcature del dialetto.

use std::collections::HashMap;

use crate::model::{Atom, Kind};
use crate::typography::EN_DASH;

/// L'ordine delle varianti decide l'annidamento a parità di estensione
/// (la prima è la più esterna).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Mark {
    Link(String),
    Font(String),
    Big,
    Small,
    Bold,
    Italic,
    Strike,
    SmallCaps,
    Sup,
    Sub,
}

impl Mark {
    fn open(&self) -> &'static str {
        match self {
            Mark::Link(_) => "[",
            Mark::Font(_) | Mark::Big | Mark::Small => "{",
            Mark::Bold => "**",
            Mark::Italic => "_",
            Mark::Strike => "~~",
            Mark::SmallCaps => "==",
            Mark::Sup => "^",
            Mark::Sub => "~",
        }
    }

    fn close(&self) -> String {
        match self {
            Mark::Link(url) => format!("]({})", url.replace(' ', "%20").replace(')', "%29")),
            Mark::Font(name) => format!(" .font-{name}}}"),
            Mark::Big => " .big}".into(),
            Mark::Small => " .small}".into(),
            _ => self.open().into(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// Corsivo in tondo e tondo in corsivo.
    pub invert_italic: bool,
    pub no_italic: bool,
    pub no_bold: bool,
    /// Ignora corpo e font diversi (nei titoli).
    pub no_size_font: bool,
    /// Dentro una cella di tabella.
    pub table: bool,
}

/// Percorso con cui un'immagine va citata nel Markdown.
pub type ImagePaths = dyn Fn(&str) -> String;

/// Nome di font utilizzabile come classe: `Courier New` → `courier-new`.
pub fn slug(font: &str) -> String {
    font.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// Il valore più frequente tra i caratteri visibili.
pub fn predominant<'a, T: std::hash::Hash + Eq + Clone + 'a>(
    atoms: impl Iterator<Item = &'a Atom>,
    key: impl Fn(&Atom) -> T,
) -> Option<T> {
    let mut counts: HashMap<T, (usize, usize)> = HashMap::new();
    for (i, atom) in atoms.filter(|a| a.char().is_some() && !a.is_space()).enumerate() {
        counts.entry(key(atom)).or_insert((0, i)).0 += 1;
    }
    // A parità di conteggio vince il valore comparso per primo.
    counts
        .into_iter()
        .max_by_key(|(_, (n, first))| (*n, usize::MAX - first))
        .map(|(value, _)| value)
}

fn marks(atoms: &[Atom], options: Options) -> Vec<Vec<Mark>> {
    // Corpo e font si confrontano con il resto del paragrafo.
    let normal = || atoms.iter().filter(|a| !a.format.sup && !a.format.sub);
    let size = predominant(normal(), |a| (a.format.size * 10.0).round() as i32)
        .map(|s| s as f32 / 10.0);
    let font = predominant(normal(), |a| slug(&a.format.font));

    atoms
        .iter()
        .map(|atom| {
            let f = &atom.format;
            let mut marks = Vec::new();
            if let Some(url) = &f.link {
                marks.push(Mark::Link(url.clone()));
            }
            if !options.no_size_font && !f.sup && !f.sub {
                let own = slug(&f.font);
                if !own.is_empty() && font.as_ref().is_some_and(|font| *font != own) {
                    marks.push(Mark::Font(own));
                }
                if let Some(size) = size {
                    if f.size >= size * 1.3 - 0.01 {
                        marks.push(Mark::Big);
                    } else if f.size <= size * 0.7 + 0.01 {
                        marks.push(Mark::Small);
                    }
                }
            }
            if f.bold && !options.no_bold {
                marks.push(Mark::Bold);
            }
            if !options.no_italic && (f.italic != options.invert_italic) {
                marks.push(Mark::Italic);
            }
            if f.strike {
                marks.push(Mark::Strike);
            }
            if f.small_caps {
                marks.push(Mark::SmallCaps);
            }
            // Il richiamo di nota ha già la sua sintassi.
            if f.sup && !matches!(atom.kind, Kind::Note(_)) {
                marks.push(Mark::Sup);
            }
            if f.sub {
                marks.push(Mark::Sub);
            }
            marks
        })
        .collect()
}

fn is_punctuation(atom: &Atom) -> bool {
    atom.char().is_some_and(|c| ".,?!:;…".contains(c))
}

/// Vero se da `from` in poi, sulla stessa riga, non c'è altro testo.
fn at_line_end(atoms: &[Atom], from: usize) -> bool {
    atoms[from..]
        .iter()
        .take_while(|a| a.kind != Kind::Break)
        .all(|a| a.is_space() || matches!(a.kind, Kind::Note(_)))
}

/// Porta i richiami di nota a sinistra della punteggiatura, salvo a fine riga.
fn move_notes(atoms: &mut [Atom]) {
    for i in 0..atoms.len() {
        if !matches!(atoms[i].kind, Kind::Note(_)) || at_line_end(atoms, i + 1) {
            continue;
        }
        let mut start = i;
        while start > 0 && is_punctuation(&atoms[start - 1]) {
            start -= 1;
        }
        atoms[start..=i].rotate_right(1);
    }
}

fn intersection(a: &[Mark], b: &[Mark]) -> Vec<Mark> {
    a.iter().filter(|m| b.contains(m)).cloned().collect()
}

/// Spazi, richiami di nota e punteggiatura mantengono uno stile solo se lo
/// hanno anche il testo che li precede e quello che li segue. Così gli spazi
/// escono dalle marcature e le sequenze uguali si uniscono.
fn settle(atoms: &[Atom], marks: &mut [Vec<Mark>]) {
    let neutral = |a: &Atom| a.is_space() || matches!(a.kind, Kind::Note(_));

    // Punteggiatura: esce dallo stile che termina con lei.
    let mut i = 0;
    while i < atoms.len() {
        if !is_punctuation(&atoms[i]) {
            i += 1;
            continue;
        }
        let mut end = i + 1;
        while end < atoms.len() && is_punctuation(&atoms[end]) {
            end += 1;
        }
        let next = (end..atoms.len()).find(|&j| !neutral(&atoms[j]));
        let before_dash = next.is_some_and(|j| atoms[j].char() == Some(EN_DASH));
        if !at_line_end(atoms, end) && !before_dash {
            let previous = (0..i).rev().find(|&j| !neutral(&atoms[j]));
            for k in i..end {
                let mut kept = previous.map_or(Vec::new(), |j| intersection(&marks[k], &marks[j]));
                kept = next.map_or(Vec::new(), |j| intersection(&kept, &marks[j]));
                marks[k] = kept;
            }
        }
        i = end;
    }

    let mut i = 0;
    while i < atoms.len() {
        if !neutral(&atoms[i]) {
            i += 1;
            continue;
        }
        let mut end = i + 1;
        while end < atoms.len() && neutral(&atoms[end]) {
            end += 1;
        }
        let shared = match (i.checked_sub(1), (end < atoms.len()).then_some(end)) {
            (Some(a), Some(b)) => intersection(&marks[a], &marks[b]),
            _ => Vec::new(),
        };
        for m in &mut marks[i..end] {
            m.clone_from(&shared);
        }
        i = end;
    }

    for (atom, m) in atoms.iter().zip(marks) {
        if atom.kind == Kind::Break {
            m.clear();
        }
    }
}

pub fn render(atoms: &[Atom], options: Options, images: &ImagePaths) -> String {
    let mut atoms = atoms.to_vec();
    move_notes(&mut atoms);
    let mut marks = marks(&atoms, options);
    settle(&atoms, &mut marks);

    let mut out = String::new();
    let mut open: Vec<Mark> = Vec::new();
    for (i, atom) in atoms.iter().enumerate() {
        let wanted = &marks[i];
        let keep = open.iter().take_while(|m| wanted.contains(m)).count();
        for mark in open.drain(keep..).rev() {
            out.push_str(&mark.close());
        }
        // Non si apre mai una marcatura su uno spazio.
        if !atom.is_space() {
            let mut new: Vec<&Mark> = wanted.iter().filter(|m| !open.contains(m)).collect();
            // Va aperta per prima la marcatura che si chiude più tardi.
            let extent = |m: &Mark| marks[i..].iter().take_while(|s| s.contains(m)).count();
            new.sort_by(|a, b| extent(b).cmp(&extent(a)).then_with(|| a.cmp(b)));
            for mark in new {
                out.push_str(mark.open());
                open.push(mark.clone());
            }
        }
        match &atom.kind {
            Kind::Char(c @ ('_' | '@' | '#')) => {
                out.push('\\');
                out.push(*c);
            }
            Kind::Char('|') if options.table => out.push_str("\\|"),
            Kind::Char('&') => out.push_str("&amp;"),
            Kind::Char('<') => out.push_str("&lt;"),
            Kind::Char('>') => out.push_str("&gt;"),
            Kind::Char(c) => out.push(*c),
            Kind::Break => out.push('\n'),
            Kind::Note(n) => out.push_str(&format!("[^{n}]")),
            Kind::Image { src, alt } => out.push_str(&format!("![{alt}]({})", images(src))),
        }
    }
    for mark in open.iter().rev() {
        out.push_str(&mark.close());
    }
    out
}

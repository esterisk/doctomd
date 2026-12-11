//! Rappresentazione intermedia del documento letto dall'HTML.

/// Formato di un singolo carattere, così come risulta da tag, CSS e attributi.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Format {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub small_caps: bool,
    pub sup: bool,
    pub sub: bool,
    /// Corpo in punti.
    pub size: f32,
    /// Prima famiglia della lista `font-family`.
    pub font: String,
    pub link: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Char(char),
    /// A capo forzato (`<br>`).
    Break,
    /// Richiamo di nota, numerato da 1.
    Note(usize),
    Image { src: String, alt: String },
}

#[derive(Debug, Clone)]
pub struct Atom {
    pub kind: Kind,
    pub format: Format,
}

impl Atom {
    pub fn char(&self) -> Option<char> {
        match self.kind {
            Kind::Char(c) => Some(c),
            _ => None,
        }
    }

    pub fn is_space(&self) -> bool {
        self.char().is_some_and(char::is_whitespace)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Debug, Default)]
pub struct Paragraph {
    pub atoms: Vec<Atom>,
    pub align: Align,
    /// Margini in punti.
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
}

#[derive(Debug)]
pub enum Item {
    Paragraph(Paragraph),
    Heading {
        level: u8,
        paragraph: Paragraph,
    },
    ListItem {
        /// Livello di annidamento, a partire da 0.
        level: usize,
        marker: Marker,
        paragraph: Paragraph,
    },
    /// Righe di celle.
    Table(Vec<Vec<Vec<Atom>>>),
}

#[derive(Debug, Clone, Copy)]
pub enum Marker {
    Bullet,
    Number(u32),
    /// Capoverso successivo al primo nella stessa voce di elenco.
    Continuation,
}

#[derive(Debug, Default)]
pub struct Document {
    pub items: Vec<Item>,
    /// `Kind::Note(n)` punta a `notes[n - 1]`.
    pub notes: Vec<Vec<Atom>>,
}

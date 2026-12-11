//! Regole tipografiche sul testo: spazi, trattini, apici e virgolette.

use crate::model::{Atom, Kind};

const DASHES: [char; 11] = [
    '-', '\u{2010}', '\u{2011}', '\u{2012}', '\u{2013}', '\u{2014}', '\u{2015}', '\u{2212}',
    '\u{FE58}', '\u{FE63}', '\u{FF0D}',
];

pub const EN_DASH: char = '\u{2013}';
const SOFT_HYPHEN: char = '\u{00AD}';

pub fn clean(atoms: &mut Vec<Atom>) {
    atoms.retain(|a| a.char() != Some(SOFT_HYPHEN));
    collapse_spaces(atoms);
    dashes(atoms);
    quotes(atoms);
}

/// Rimuove gli spazi doppi e quelli a inizio e fine riga, e gli a capo
/// iniziali e finali del paragrafo.
fn collapse_spaces(atoms: &mut Vec<Atom>) {
    let mut out: Vec<Atom> = Vec::with_capacity(atoms.len());
    for atom in atoms.drain(..) {
        if atom.is_space() {
            match out.last_mut() {
                None => {}
                Some(last) if last.kind == Kind::Break => {}
                // Di una sequenza di spazi ne resta uno solo, semplice.
                Some(last) if last.is_space() => last.kind = Kind::Char(' '),
                Some(_) => out.push(atom),
            }
        } else {
            if atom.kind == Kind::Break {
                while out.last().is_some_and(Atom::is_space) {
                    out.pop();
                }
            }
            out.push(atom);
        }
    }
    while out
        .last()
        .is_some_and(|a| a.is_space() || a.kind == Kind::Break)
    {
        out.pop();
    }
    let leading = out.iter().take_while(|a| a.kind == Kind::Break).count();
    out.drain(..leading);
    *atoms = out;
}

/// Un trattino singolo tra due lettere o cifre è corto (`-`); vicino a uno
/// spazio o a inizio/fine riga diventa medio (`–`).
fn dashes(atoms: &mut [Atom]) {
    let is_dash = |c: Option<char>| c.is_some_and(|c| DASHES.contains(&c));
    for i in 0..atoms.len() {
        if !is_dash(atoms[i].char()) {
            continue;
        }
        let before = i.checked_sub(1).map(|j| &atoms[j]);
        let after = atoms.get(i + 1);
        // Sequenze come `--` restano come sono.
        if is_dash(before.and_then(Atom::char)) || is_dash(after.and_then(Atom::char)) {
            continue;
        }
        let alnum = |a: Option<&Atom>| a.and_then(Atom::char).is_some_and(char::is_alphanumeric);
        let boundary = |a: Option<&Atom>| a.is_none_or(|a| a.is_space() || a.kind == Kind::Break);
        let replacement = if alnum(before) && alnum(after) {
            '-'
        } else if boundary(before) || boundary(after) {
            EN_DASH
        } else {
            continue;
        };
        atoms[i].kind = Kind::Char(replacement);
    }
}

/// Trasforma apici e virgolette dritti in quelli tipografici.
fn quotes(atoms: &mut [Atom]) {
    for i in 0..atoms.len() {
        let Some(quote @ ('"' | '\'')) = atoms[i].char() else {
            continue;
        };
        let before = i.checked_sub(1).and_then(|j| atoms[j].char());
        let after = atoms.get(i + 1).and_then(Atom::char);
        let opening = match before {
            None => true,
            Some(c) => c.is_whitespace() || "([{«“‘–—/".contains(c),
        } && after.is_some_and(|c| !c.is_whitespace());
        let replacement = match (quote, opening) {
            ('"', true) => '“',
            ('"', false) => '”',
            // Elisione davanti a un numero: ’90.
            ('\'', true) if after.is_some_and(|c| c.is_ascii_digit()) => '’',
            ('\'', true) => '‘',
            _ => '’',
        };
        atoms[i].kind = Kind::Char(replacement);
    }
}

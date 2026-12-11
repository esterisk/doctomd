//! Conversione di documenti nel Markdown per l'impaginazione di ebook.
//! Le regole del dialetto sono descritte in `blueprint.txt`.

mod css;
mod html;
mod inline;
mod layout;
mod model;
pub mod office;
mod typography;

use std::cell::RefCell;
use std::rc::Rc;

pub struct Conversion {
    pub markdown: String,
    /// Immagini citate: (percorso nell'HTML, nome del file nel Markdown).
    pub images: Vec<(String, String)>,
}

/// Converte l'HTML in Markdown. Le immagini locali vengono citate come
/// `<image_dir>/<nome file>`; copiarle è compito del chiamante.
pub fn convert_html(source: &str, image_dir: &str) -> Conversion {
    let images = Rc::new(RefCell::new(Vec::new()));
    let found = Rc::clone(&images);
    let dir = image_dir.replace(' ', "%20");
    let paths = move |src: &str| {
        if src.starts_with("data:") || src.contains("://") {
            return src.to_string();
        }
        let name = src.rsplit('/').next().unwrap_or(src).to_string();
        let path = format!("{dir}/{name}");
        found.borrow_mut().push((src.to_string(), name));
        path
    };
    let markdown = layout::compose(html::parse(source), &paths);
    let images = images.borrow().clone();
    Conversion { markdown, images }
}

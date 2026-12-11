//! Il minimo di CSS necessario per interpretare l'HTML di LibreOffice:
//! regole semplici (`tag`, `.classe`, `tag.classe`, `#id`), attributi di
//! presentazione e attributo `style`.

use scraper::ElementRef;

use crate::model::{Align, Format};

/// Corpo di riferimento quando il documento non ne dichiara uno.
pub const BASE_SIZE: f32 = 12.0;

/// Stile calcolato di un elemento.
#[derive(Debug, Clone)]
pub struct Computed {
    // Proprietà ereditate
    pub format: Format,
    pub align: Align,
    /// Rientro accumulato dai contenitori (es. `blockquote`).
    pub indent: f32,
    // Proprietà del solo elemento
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
}

impl Default for Computed {
    fn default() -> Self {
        Computed {
            format: Format {
                size: BASE_SIZE,
                ..Format::default()
            },
            align: Align::Left,
            indent: 0.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            margin_left: 0.0,
        }
    }
}

struct Rule {
    tag: Option<String>,
    class: Option<String>,
    id: Option<String>,
    declarations: Vec<(String, String)>,
}

impl Rule {
    fn matches(&self, element: ElementRef) -> bool {
        let value = element.value();
        self.tag.as_deref().is_none_or(|t| t == value.name())
            && self
                .class
                .as_deref()
                .is_none_or(|c| has_class(element, c))
            && self.id.as_deref().is_none_or(|i| value.attr("id") == Some(i))
    }

    fn specificity(&self) -> u32 {
        u32::from(self.id.is_some()) * 100
            + u32::from(self.class.is_some()) * 10
            + u32::from(self.tag.is_some())
    }
}

pub fn has_class(element: ElementRef, class: &str) -> bool {
    element
        .value()
        .attr("class")
        .is_some_and(|list| list.split_whitespace().any(|c| c.eq_ignore_ascii_case(class)))
}

#[derive(Default)]
pub struct Stylesheet {
    rules: Vec<Rule>,
}

impl Stylesheet {
    pub fn add(&mut self, css: &str) {
        let css = strip_comments(css);
        for block in css.split('}') {
            let Some((selectors, body)) = block.split_once('{') else {
                continue;
            };
            let declarations = parse_declarations(body);
            for selector in selectors.split(',') {
                let selector = selector.trim().trim_start_matches("<!--").trim();
                // Selettori composti, pseudo-classi e at-rule non servono.
                if selector.is_empty() || selector.contains([' ', ':', '@', '>', '[']) {
                    continue;
                }
                let (rest, id) = match selector.split_once('#') {
                    Some((rest, id)) => (rest, Some(id.to_string())),
                    None => (selector, None),
                };
                let (tag, class) = match rest.split_once('.') {
                    Some((tag, class)) => (tag, Some(class.to_string())),
                    None => (rest, None),
                };
                self.rules.push(Rule {
                    tag: (!tag.is_empty() && tag != "*").then(|| tag.to_lowercase()),
                    class,
                    id,
                    declarations: declarations.clone(),
                });
            }
        }
        // Ordinamento stabile: a parità di specificità vince l'ultima regola.
        self.rules.sort_by_key(Rule::specificity);
    }

    pub fn compute(&self, element: ElementRef, parent: &Computed) -> Computed {
        let mut style = Computed {
            margin_top: 0.0,
            margin_bottom: 0.0,
            margin_left: 0.0,
            ..parent.clone()
        };
        let value = element.value();
        let name = value.name();

        match name {
            "b" | "strong" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => style.format.bold = true,
            "i" | "em" | "cite" => style.format.italic = true,
            "s" | "strike" | "del" => style.format.strike = true,
            "sup" => style.format.sup = true,
            "sub" => style.format.sub = true,
            "center" => style.align = Align::Center,
            "blockquote" => style.indent += 3.0 * BASE_SIZE,
            _ => {}
        }

        for rule in self.rules.iter().filter(|r| r.matches(element)) {
            for (property, v) in &rule.declarations {
                apply(&mut style, parent, property, v);
            }
        }

        if let Some(align) = value.attr("align") {
            // Su immagini e tabelle `align` ha un altro significato.
            if !matches!(name, "img" | "table") {
                apply(&mut style, parent, "text-align", align);
            }
        }
        if name == "font" {
            if let Some(face) = value.attr("face") {
                apply(&mut style, parent, "font-family", face);
            }
            if let Some(size) = value.attr("size").and_then(|s| s.parse::<usize>().ok()) {
                const SIZES: [f32; 7] = [7.5, 10.0, 12.0, 13.5, 18.0, 24.0, 36.0];
                style.format.size = SIZES[size.clamp(1, 7) - 1];
            }
        }
        if let Some(inline) = value.attr("style") {
            for (property, v) in parse_declarations(inline) {
                apply(&mut style, parent, &property, &v);
            }
        }
        style
    }
}

fn strip_comments(css: &str) -> String {
    let mut out = String::new();
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = rest[start..].find("*/").map_or("", |end| &rest[start + end + 2..]);
    }
    out.push_str(rest);
    out
}

fn parse_declarations(body: &str) -> Vec<(String, String)> {
    body.split(';')
        .filter_map(|d| d.split_once(':'))
        .map(|(p, v)| {
            let v = v.trim().trim_end_matches("!important").trim();
            (p.trim().to_lowercase(), v.to_string())
        })
        .collect()
}

fn apply(style: &mut Computed, parent: &Computed, property: &str, value: &str) {
    let lower = value.to_lowercase();
    let em = style.format.size;
    match property {
        "font-weight" => {
            style.format.bold = match lower.as_str() {
                "bold" | "bolder" => true,
                _ => lower.parse::<u32>().is_ok_and(|w| w > 400),
            }
        }
        "font-style" => style.format.italic = lower == "italic" || lower == "oblique",
        "font-variant" | "font-variant-caps" => style.format.small_caps = lower.contains("small-caps"),
        "text-decoration" | "text-decoration-line" => {
            if lower.contains("line-through") {
                style.format.strike = true;
            }
        }
        "vertical-align" => match lower.as_str() {
            "super" => style.format.sup = true,
            "sub" => style.format.sub = true,
            _ => {}
        },
        "font-size" => {
            if let Some(percent) = lower.strip_suffix('%') {
                if let Ok(p) = percent.trim().parse::<f32>() {
                    style.format.size = parent.format.size * p / 100.0;
                }
            } else if let Some(size) = length(&lower, parent.format.size) {
                style.format.size = size;
            }
        }
        "font-family" => {
            let first = value.split(',').next().unwrap_or("");
            style.format.font = first.trim().trim_matches(['"', '\'']).trim().to_string();
        }
        "text-align" => {
            style.align = match lower.as_str() {
                "center" => Align::Center,
                "right" | "end" => Align::Right,
                "justify" => Align::Justify,
                "left" | "start" => Align::Left,
                _ => style.align,
            }
        }
        "margin" => {
            let parts: Vec<f32> = lower
                .split_whitespace()
                .map(|p| length(p, em).unwrap_or(0.0))
                .collect();
            let (top, bottom, left) = match parts[..] {
                [a] => (a, a, a),
                [v, h] => (v, v, h),
                [t, h, b] => (t, b, h),
                [t, _, b, l] => (t, b, l),
                _ => return,
            };
            style.margin_top = top;
            style.margin_bottom = bottom;
            style.margin_left = left;
        }
        "margin-top" => style.margin_top = length(&lower, em).unwrap_or(0.0),
        "margin-bottom" => style.margin_bottom = length(&lower, em).unwrap_or(0.0),
        "margin-left" => style.margin_left = length(&lower, em).unwrap_or(0.0),
        _ => {}
    }
}

/// Converte una lunghezza CSS in punti.
fn length(value: &str, em: f32) -> Option<f32> {
    let split = value
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .unwrap_or(value.len());
    let number: f32 = value[..split].parse().ok()?;
    let factor = match value[split..].trim() {
        "pt" => 1.0,
        "px" => 0.75,
        "cm" => 72.0 / 2.54,
        "mm" => 72.0 / 25.4,
        "in" => 72.0,
        "pc" => 12.0,
        "em" | "rem" => em,
        "" if number == 0.0 => 0.0,
        _ => return None,
    };
    Some(number * factor)
}

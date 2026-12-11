//! Un test per ogni regola di `blueprint.txt`.

fn md(body: &str) -> String {
    let html = format!("<html><body>{body}</body></html>");
    tomd::convert_html(&html, "img").markdown
}

/// Un singolo paragrafo, senza l'a capo finale.
fn par(content: &str) -> String {
    md(&format!("<p>{content}</p>")).trim_end().to_string()
}

#[test]
fn paragrafi_senza_righe_bianche() {
    assert_eq!(md("<p>uno</p><p>due</p>"), "uno\ndue\n");
}

#[test]
fn riga_vuota_o_margine_di_un_em() {
    assert_eq!(md("<p>uno</p><p><br/></p><p><br/></p><p>due</p>"), "uno\n\ndue\n");
    assert_eq!(md("<p>uno</p><p style=\"margin-top: 1em\">due</p>"), "uno\n\ndue\n");
    assert_eq!(md("<p>uno</p><p style=\"margin-top: 0.25cm\">due</p>"), "uno\ndue\n");
}

#[test]
fn spazi() {
    assert_eq!(par("  uno   due&nbsp; tre   "), "uno due tre");
}

#[test]
fn trattini() {
    assert_eq!(par("sì - no"), "sì – no");
    assert_eq!(par("— Ciao —disse."), "– Ciao –disse.");
    assert_eq!(par("anni 1990–2000, ben—noto"), "anni 1990-2000, ben-noto");
}

#[test]
fn caratteri_da_proteggere() {
    assert_eq!(par("a_b @c #d"), "a\\_b \\@c \\#d");
}

#[test]
fn apici_e_virgolette() {
    assert_eq!(par("\"l'amico\""), "“l’amico”");
    assert_eq!(par("disse 'no' negli anni '90"), "disse ‘no’ negli anni ’90");
}

#[test]
fn stili_di_carattere() {
    assert_eq!(par("<i>a</i> x <em>b</em>"), "_a_ x _b_");
    assert_eq!(par("x <span style=\"font-style: italic\">a</span>"), "x _a_");
    assert_eq!(par("x <b>a</b> <strong>b</strong>"), "x **a b**");
    assert_eq!(par("x <span style=\"font-weight: 600\">a</span>"), "x **a**");
    assert_eq!(par("x<sup>2</sup> H<sub>2</sub>O"), "x^2^ H~2~O");
    assert_eq!(par("x <span style=\"font-variant: small-caps\">Roma</span>"), "x ==Roma==");
    assert_eq!(par("x <s>no</s>"), "x ~~no~~");
}

#[test]
fn stili_da_classi_css() {
    let html = "<html><head><style>span.c { font-style: italic } .g { font-weight: bold }</style></head>\
                <body><p>x <span class=\"c\">a</span> <span class=\"g\">b</span></p></body></html>";
    assert_eq!(tomd::convert_html(html, "img").markdown, "x _a_ **b**\n");
}

#[test]
fn corpo_e_font_diversi() {
    assert_eq!(
        par("testo normale <span style=\"font-size: 18pt\">su</span> <span style=\"font-size: 8pt\">giù</span>"),
        "testo normale {su .big} {giù .small}"
    );
    assert_eq!(
        par("testo normale <font face=\"Courier New, serif\">codice</font>"),
        "testo normale {codice .font-courier-new}"
    );
}

#[test]
fn sequenze_uguali_si_uniscono() {
    assert_eq!(par("x <i>a</i> <i>b</i> y"), "x _a b_ y");
}

#[test]
fn spazi_fuori_dagli_stili() {
    assert_eq!(par("ha scritto<i> Terra </i>nel 1987."), "ha scritto _Terra_ nel 1987.");
}

#[test]
fn punteggiatura_fuori_dagli_stili() {
    assert_eq!(par("x <i>due,</i> tre"), "x _due_, tre");
    assert_eq!(par("x <i>uno, due</i> tre"), "x _uno, due_ tre");
    assert_eq!(par("questa è la <i>fine.</i>"), "questa è la _fine._");
    assert_eq!(par("come si è <i>detto.</i> - poi"), "come si è _detto._ – poi");
}

#[test]
fn titoli() {
    assert_eq!(
        md("<p>a</p><h1>Uno</h1><h2><b>Due</b></h2><p>b</p>"),
        "a\n\n# Uno\n\n## Due\n\nb\n"
    );
}

#[test]
fn grassetto_isolato_diventa_titolo() {
    assert_eq!(md("<p><b>Capitolo</b></p><p><br/></p><p>testo</p>"), "# Capitolo\n\ntesto\n");
    assert_eq!(md("<p><b>non titolo</b></p><p>testo</p>"), "**non titolo**\ntesto\n");
}

#[test]
fn titolo_di_parte() {
    assert_eq!(md("<h1>Parte prima</h1>"), "# Parte prima .parte\n");
    assert_eq!(md("<h1>La partenza</h1>"), "# La partenza\n");
}

#[test]
fn parole_che_fanno_un_titolo() {
    assert_eq!(
        md("<p>Capitolo 1</p><p><br/></p><p>testo</p>"),
        "# Capitolo 1\n\ntesto\n"
    );
    // Prevale sulle classi di blocco.
    assert_eq!(
        md("<p align=\"center\">PROLOGO</p><p><br/></p><p>testo</p>"),
        "# PROLOGO\n\ntesto\n"
    );
    assert_eq!(
        md("<p><i>Epilogo</i></p><p><br/></p><p>testo</p>"),
        "# _Epilogo_\n\ntesto\n"
    );
    // Senza riga bianca, o in un paragrafo lungo, resta testo.
    assert_eq!(md("<p>Capitolo 1</p><p>testo</p>"), "Capitolo 1\ntesto\n");
    let lungo = format!("Nel capitolo precedente {}", "abbiamo visto ".repeat(8));
    assert!(!md(&format!("<p>{lungo}</p><p><br/></p><p>testo</p>")).starts_with('#'));
}

#[test]
fn titoli_di_peritesto() {
    assert_eq!(md("<h1>Introduzione</h1>"), "# Introduzione .peritesto\n");
    assert_eq!(
        md("<p>Ringraziamenti</p><p><br/></p>"),
        "# Ringraziamenti .peritesto\n"
    );
    assert_eq!(md("<h1>Prologo</h1>"), "# Prologo\n");
    assert_eq!(md("<h2>Prefazione</h2>"), "## Prefazione\n");
}

#[test]
fn paragrafo_breve_in_corsivo() {
    assert_eq!(
        md("<p>a</p><p><br/></p><p><i>A mia madre</i></p><p><br/></p><p>b</p>"),
        "a\n\n@ A mia madre\n\nb\n"
    );
}

#[test]
fn separatore() {
    assert_eq!(
        md("<p>a</p><p align=\"center\"><b> * * * </b></p><p>b</p>"),
        "a\n\n***\n\nb\n"
    );
}

#[test]
fn citazione() {
    assert_eq!(
        md("<p>testo normale.</p><p style=\"margin-left: 1.5cm\">uno</p>\
            <p style=\"margin-left: 1.5cm\">due</p><p>testo normale.</p>"),
        "testo normale.\n\n{ .citazione\nuno\ndue\n}\n\ntesto normale.\n"
    );
}

#[test]
fn poesia_e_unione_dei_blocchi() {
    assert_eq!(
        md("<p><i>primo verso</i></p><p><i>secondo verso</i></p><p><br/></p>\
            <p><i>terzo verso</i></p><p><i>quarto verso</i></p>"),
        "{ .poesia\nprimo verso\nsecondo verso\n\nterzo verso\nquarto verso\n}\n"
    );
}

#[test]
fn corsivo_invertito() {
    let lungo = "e poi ancora molte altre parole per superare la soglia dei cento caratteri";
    assert_eq!(
        md(&format!(
            "<p><i>Philip Dick ha scritto </i>The man in the High Castle<i> nel 1965, {lungo}.</i></p>"
        )),
        format!(
            "{{ .corsivo\nPhilip Dick ha scritto _The man in the High Castle_ nel 1965, {lungo}.\n}}\n"
        )
    );
}

#[test]
fn allineamenti() {
    assert_eq!(md("<p align=\"right\">x</p>"), "{ .epigrafe\nx\n}\n");
    assert_eq!(md("<p align=\"center\">ATTENZIONE</p>"), "{ .cartello\nATTENZIONE\n}\n");
    assert_eq!(md("<p style=\"text-align: center\">Altro</p>"), "{ .centrato\nAltro\n}\n");
}

#[test]
fn blocco_in_altro_font() {
    assert_eq!(
        md("<p style=\"font-family: Georgia\">il testo normale del documento è questo</p>\
            <p style=\"font-family: Courier\">diverso</p>"),
        "il testo normale del documento è questo\n\n{ .SND-font-courier\ndiverso\n}\n"
    );
}

#[test]
fn elenchi() {
    assert_eq!(
        md("<ul><li><p>a</p><ul><li>b</li></ul></ul>"),
        "* a\n    * b\n"
    );
    assert_eq!(md("<ol start=\"3\"><li>c</li><li>d</li></ol>"), "3) c\n4) d\n");
}

#[test]
fn elenco_spezzato_da_rinumerare() {
    assert_eq!(
        md("<ol><li>a</li></ol><ol><li>b</li></ol><p>x</p><ol><li>c</li></ol>"),
        "1) a\n2) b\nx\n3) c\n"
    );
}

#[test]
fn note() {
    let nota = |n: u8| {
        format!("<a class=\"sdfootnoteanc\" href=\"#sdfootnote{n}sym\"><sup>{n}</sup></a>")
    };
    let body = format!(
        "<p>testo testo,{} e così va.{}</p>\
         <div id=\"sdfootnote1\"><p><a class=\"sdfootnotesym\">1</a>Prima.</p><p>Seconda.</p></div>\
         <div id=\"sdfootnote2\"><p><a class=\"sdfootnotesym\">2</a>Altra.</p></div>",
        nota(1),
        nota(2)
    );
    assert_eq!(
        md(&body),
        "testo testo[^1], e così va.[^2]\n\n[^1]: Prima.¶¶Seconda.\n[^2]: Altra.\n"
    );
}

#[test]
fn link_tabelle_immagini() {
    assert_eq!(par("<a href=\"https://x.it/a_b\">sito</a>"), "[sito](https://x.it/a_b)");
    assert_eq!(
        md("<table><tr><td><p>A</p></td><td><p>B</p></td></tr><tr><td>1</td><td>2</td></tr></table>"),
        "| A | B |\n| --- | --- |\n| 1 | 2 |\n"
    );
    assert_eq!(par("<img src=\"foto.png\" alt=\"Foto\">"), "![Foto](img/foto.png)");
}

#[test]
fn nota_senza_link_di_ritorno() {
    let body = "<p>testo<a class=\"sdfootnoteanc\" href=\"#sdfootnote1sym\"><sup>1</sup></a></p>\
        <div id=\"sdfootnote1\"><p><a class=\"sdfootnotesym-western\" name=\"sdfootnote1sym\" \
        href=\"#sdfootnote1anc\">1</a> La lista.</p></div>";
    assert_eq!(md(body), "testo[^1]\n\n[^1]: La lista.\n");
}

#[test]
fn segnaposto_immagine() {
    assert_eq!(par("IMMAGINE 3"), "/immagine-3.jpg");
    assert_eq!(par("<b>IMMAGINE (12)</b>"), "/immagine-12.jpg");
    assert_eq!(par("IMMAGINE mappa_di-Roma.png"), "/mappa_di-Roma.png");
    // Niente delimitatori di blocco, anche se centrato.
    assert_eq!(
        md("<p>a</p><p align=\"center\">IMMAGINE 1</p><p>b</p>"),
        "a\n/immagine-1.jpg\nb\n"
    );
    // Con altro testo resta un paragrafo normale.
    assert_eq!(par("IMMAGINE 3 del catalogo"), "IMMAGINE 3 del catalogo");
}

#[test]
fn entita_html() {
    assert_eq!(par("Tom &amp; Jerry: 1 &lt; 2 &gt; 0"), "Tom &amp; Jerry: 1 &lt; 2 &gt; 0");
    // Gli indirizzi dei link restano intatti.
    assert_eq!(
        par("<a href=\"https://x.it/?a=1&amp;b=2\">A&amp;B</a>"),
        "[A&amp;B](https://x.it/?a=1&b=2)"
    );
}

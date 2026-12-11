# ToMd

ToMd converte documenti **doc, docx, rtf e odt** in un Markdown pensato per l'impaginazione di ebook. Oltre alle marcature consuete, riconosce dalla formattazione del documento titoli, citazioni, poesie, epigrafi e altri elementi, e assegna loro una classe.

La conversione avviene in due passi: LibreOffice trasforma il documento in HTML, poi ToMd trasforma l'HTML in Markdown, ripulendo anche la tipografia.

## Requisiti

- macOS
- [LibreOffice](https://it.libreoffice.org/) installato in Applicazioni
- [Rust](https://www.rust-lang.org/it/), solo per compilare il programma

## Installazione

Dalla cartella del progetto:

```bash
./macos/build-app.sh
```

Il comando crea `dist/ToMd.app`, che puoi spostare in Applicazioni o nel Dock. Dopo ogni modifica al programma va rieseguito.

## Uso

### Con l'app

Trascina uno o più documenti sull'icona di ToMd. Con un doppio clic sull'app puoi invece sceglierli da una finestra. Al termine arriva una notifica; se qualcosa va storto compare un avviso con il motivo.

### Da terminale

```bash
cargo run --release -- libro.docx                # crea src.md
cargo run --release -- uno.docx due.odt          # crea uno.md e due.md
cargo run --release -- libro.docx -o altro.md    # nome a scelta
```

## File prodotti

I file vengono creati nella stessa cartella del documento.

| Documenti convertiti | Nome del Markdown |
|---|---|
| uno | `src.md` |
| più di uno | quello di ciascun documento (`libro.md`) |

Un file già esistente non va perso: viene rinominato aggiungendo il primo numero libero (`src1.md`, `src2.md`, …). Fa eccezione il nome indicato con `-o`, che viene sovrascritto.

Le immagini del documento vengono salvate nella cartella `images`.

## Il Markdown prodotto

### Stili di carattere

| Nel documento | Nel Markdown |
|---|---|
| corsivo | `_testo_` |
| grassetto | `**testo**` |
| barrato | `~~testo~~` |
| maiuscoletto | `==testo==` |
| apice | `^testo^` |
| pedice | `~testo~` |
| corpo più grande di almeno il 30% | `{testo .big}` |
| corpo più piccolo di almeno il 30% | `{testo .small}` |
| font diverso dal resto del paragrafo | `{testo .font-nomefont}` |

### Paragrafi

Ogni paragrafo occupa una riga. Una riga vuota compare solo se c'è nel documento, o se il margine del paragrafo è di almeno 1 em.

| Nel documento | Nel Markdown |
|---|---|
| titolo | `# Titolo` (`##`, `###`… per i livelli successivi) |
| paragrafo in grassetto con una riga vuota sopra o sotto | `# Titolo` |
| paragrafo breve con una riga vuota sopra o sotto e la parola *capitolo, introduzione, prefazione, postfazione, ringraziamenti, prologo* o *epilogo* | `# Capitolo 1` |
| titolo con la parola *parte* | `# Parte prima .parte` |
| titolo principale con la parola *introduzione, prefazione, postfazione* o *ringraziamenti* | `# Introduzione .peritesto` |
| paragrafo breve, tutto in corsivo, tra due righe vuote | `@ testo` |
| paragrafo di soli asterischi | `***` |
| paragrafo con il solo testo `IMMAGINE 3` | `/immagine-3.jpg` |
| paragrafo con il solo testo `IMMAGINE mappa.png` | `/mappa.png` |

"Breve" significa meno di 100 caratteri.

### Blocchi

Paragrafi consecutivi con lo stesso stile vengono racchiusi in un blocco:

```
{ .citazione
prima riga della citazione
seconda riga della citazione
}
```

| Nel documento | Classe |
|---|---|
| testo rientrato di almeno 1 em | `.citazione` |
| più righe brevi in corsivo | `.poesia` |
| testo in gran parte in corsivo (almeno il 70%) | `.corsivo`, con corsivo e tondo invertiti |
| testo allineato a destra | `.epigrafe` |
| testo centrato, tutto maiuscolo o maiuscoletto | `.cartello` |
| altro testo centrato | `.centrato` |
| testo in un font diverso da quello del documento | `.SND-font-nomefont` |

### Elenchi, note, link e tabelle

- Elenchi puntati con `*`, numerati con `1)`, `2)`, …
- Le note sono richiamate con `[^1]` e raccolte in fondo al file; gli a capo al loro interno diventano `¶¶`.
- Link, tabelle e immagini seguono il Markdown classico.

### Pulizia del testo

- Spazi doppi e spazi a fine paragrafo vengono rimossi.
- Apici e virgolette diventano tipografici: `"l'amico"` → `“l’amico”`.
- I trattini tra due lettere o cifre sono corti (`-`), quelli accanto a uno spazio diventano medi (`–`).
- Spazi e punteggiatura vengono portati fuori dagli stili di carattere.
- `_`, `@` e `#` presenti nel testo sono preceduti da `\`.
- `&`, `<` e `>` diventano `&amp;`, `&lt;` e `&gt;`.

## Sviluppo

Le regole di conversione sono descritte in `blueprint.txt` e verificate dai test:

```bash
cargo test
```

| File | Contenuto |
|---|---|
| `src/office.rs` | conversione in HTML con LibreOffice |
| `src/html.rs`, `src/css.rs` | lettura dell'HTML e degli stili |
| `src/typography.rs` | pulizia del testo |
| `src/inline.rs` | stili di carattere |
| `src/layout.rs` | titoli, paragrafi e blocchi |
| `macos/` | app con trascinamento dei file |

Se LibreOffice è installato in una posizione diversa, indica il percorso di `soffice` nella variabile d'ambiente `TOMD_SOFFICE`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::Parser;

/// Cartella delle immagini, accanto al file Markdown.
const IMAGE_DIR: &str = "images";

/// Nome del file Markdown quando si converte un solo documento senza `-o`.
const DEFAULT_OUTPUT: &str = "src.md";

/// Converte documenti doc, docx, rtf e odt in Markdown per ebook.
///
/// Il Markdown viene creato accanto al documento: con un solo documento si
/// chiama src.md, con più documenti ognuno prende il nome del suo. Un file già
/// presente non viene perso: è rinominato aggiungendo un numero (src1.md,
/// src2.md, ecc.).
#[derive(Parser)]
#[command(version)]
struct Args {
    /// Documenti da convertire (doc, docx, rtf, odt o html)
    #[arg(required = true)]
    inputs: Vec<PathBuf>,

    /// File Markdown da creare, con un solo documento; se esiste viene sovrascritto
    #[arg(short, long)]
    output: Option<PathBuf>,
}

fn main() -> ExitCode {
    let args = Args::parse();
    let single = args.inputs.len() == 1;
    if args.output.is_some() && !single {
        eprintln!("errore: -o si può usare con un solo documento");
        return ExitCode::FAILURE;
    }

    let mut status = ExitCode::SUCCESS;
    for input in &args.inputs {
        // L'errore su un documento non ferma gli altri.
        let result = match &args.output {
            Some(output) => convert(input, output, false),
            None if single => convert(input, &input.with_file_name(DEFAULT_OUTPUT), true),
            None => convert(input, &input.with_extension("md"), true),
        };
        if let Err(e) = result {
            eprintln!("errore in {}: {e:#}", input.display());
            status = ExitCode::FAILURE;
        }
    }
    status
}

fn convert(input: &Path, output: &Path, preserve: bool) -> Result<()> {
    let extension = input
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    let work_dir = tempfile::tempdir().context("impossibile creare una cartella temporanea")?;
    let html = match extension.as_str() {
        "doc" | "docx" | "rtf" | "odt" => tomd::office::to_html(input, work_dir.path())?,
        "html" | "htm" => input.to_path_buf(),
        _ => bail!("formato non supportato: usa doc, docx, rtf, odt o html"),
    };
    let bytes = fs::read(&html).with_context(|| format!("impossibile leggere {}", html.display()))?;

    let conversion = tomd::convert_html(&String::from_utf8_lossy(&bytes), IMAGE_DIR);

    let parent = |p: &Path| p.parent().map(Path::to_path_buf).unwrap_or_default();
    if !conversion.images.is_empty() {
        let target = parent(output).join(IMAGE_DIR);
        fs::create_dir_all(&target)
            .with_context(|| format!("impossibile creare {}", target.display()))?;
        for (src, name) in &conversion.images {
            let source = parent(&html).join(src);
            if let Err(e) = fs::copy(&source, target.join(name)) {
                eprintln!("attenzione: immagine {src} non copiata: {e}");
            }
        }
    }
    // Solo ora che la conversione è riuscita si sposta il vecchio file.
    if preserve && output.exists() {
        let backup = keep_previous(output)?;
        eprintln!("Il precedente {} è ora {}", output.display(), backup.display());
    }
    fs::write(output, conversion.markdown)
        .with_context(|| format!("impossibile scrivere {}", output.display()))?;
    eprintln!("Creato {}", output.display());
    Ok(())
}

/// Rinomina `nome.md` nel primo nome libero tra `nome1.md`, `nome2.md`, ecc.
fn keep_previous(path: &Path) -> Result<PathBuf> {
    let stem = path
        .file_stem()
        .context("nome di file non valido")?
        .to_string_lossy();
    let backup = (1u32..)
        .map(|n| path.with_file_name(format!("{stem}{n}.md")))
        .find(|p| !p.exists())
        .context("nessun nome libero per conservare il vecchio file")?;
    fs::rename(path, &backup)
        .with_context(|| format!("impossibile rinominare {}", path.display()))?;
    Ok(backup)
}

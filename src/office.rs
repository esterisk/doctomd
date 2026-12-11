//! Conversione in HTML con LibreOffice in modalità headless.

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use anyhow::{Context, Result, bail};

/// Cerca l'eseguibile: variabile `TOMD_SOFFICE`, percorsi noti, poi `PATH`.
fn soffice() -> Result<PathBuf> {
    if let Some(path) = env::var_os("TOMD_SOFFICE") {
        return Ok(path.into());
    }
    let known = [
        "/Applications/LibreOffice.app/Contents/MacOS/soffice",
        "/usr/bin/soffice",
        "/usr/local/bin/soffice",
    ];
    if let Some(path) = known.iter().map(Path::new).find(|p| p.is_file()) {
        return Ok(path.to_path_buf());
    }
    env::var_os("PATH")
        .and_then(|paths| {
            env::split_paths(&paths)
                .flat_map(|dir| [dir.join("soffice"), dir.join("libreoffice")])
                .find(|p| p.is_file())
        })
        .context("LibreOffice non trovato: installalo o imposta la variabile TOMD_SOFFICE")
}

/// Profilo di LibreOffice riservato a tomd e conservato tra una conversione e
/// l'altra: crearlo ogni volta raddoppia i tempi.
fn cached_profile() -> Option<PathBuf> {
    let home = PathBuf::from(env::var_os("HOME")?);
    let cache = if cfg!(target_os = "macos") {
        home.join("Library/Caches")
    } else {
        home.join(".cache")
    };
    Some(cache.join("tomd/libreoffice"))
}

/// URL `file://` di un percorso assoluto.
fn file_url(path: &Path) -> String {
    let mut url = String::from("file://");
    for byte in path.as_os_str().as_encoded_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~".contains(byte) {
            url.push(char::from(*byte));
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

fn run(soffice: &Path, profile: &Path, input: &Path, out_dir: &Path) -> Result<Output> {
    // Un profilo separato permette di convertire anche con LibreOffice aperto.
    Command::new(soffice)
        .arg(format!("-env:UserInstallation={}", file_url(profile)))
        .args(["--headless", "--convert-to", "html", "--outdir"])
        .arg(out_dir)
        .arg(input)
        .output()
        .context("impossibile avviare LibreOffice")
}

/// Converte `input` in HTML dentro `work_dir` e restituisce il file creato.
/// Le immagini vengono salvate nella stessa cartella.
pub fn to_html(input: &Path, work_dir: &Path) -> Result<PathBuf> {
    let input = input
        .canonicalize()
        .with_context(|| format!("file non trovato: {}", input.display()))?;
    let soffice = soffice()?;
    let out_dir = work_dir.join("html");
    let stem = input.file_stem().context("nome di file non valido")?;
    let mut name = stem.to_os_string();
    name.push(".html");
    let html = out_dir.join(name);

    // LibreOffice può uscire con successo anche se la conversione fallisce:
    // conta solo che il file sia stato creato.
    if let Some(profile) = cached_profile() {
        run(&soffice, &profile, &input, &out_dir)?;
        if html.is_file() {
            return Ok(html);
        }
    }
    // Il profilo conservato può essere occupato da un'altra conversione in
    // corso, o danneggiato: si riprova con uno usa e getta.
    let output = run(&soffice, &work_dir.join("profile"), &input, &out_dir)?;
    if !html.is_file() {
        bail!(
            "LibreOffice non è riuscito a convertire il file:\n{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(html)
}

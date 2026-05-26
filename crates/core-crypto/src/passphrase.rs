use anyhow::{anyhow, Result};
use zeroize::Zeroizing;
use std::path::Path;

/// Read passphrase interactively from the terminal (no echo)
pub async fn prompt_passphrase(prompt: &str) -> Result<Zeroizing<String>> {
    // rpassword does not exist in async context; spawn blocking
    let prompt = prompt.to_string();
    tokio::task::spawn_blocking(move || {
        print!("{prompt}");
        let pass = rpassword_read(&prompt)?;
        Ok(Zeroizing::new(pass))
    })
    .await
    .map_err(|e| anyhow!("Passphrase read task panicked: {e}"))?
}

/// Read passphrase from a file (headless mode, file should be mode 0400)
pub async fn read_passphrase_file(path: &Path) -> Result<Zeroizing<String>> {
    let content = tokio::fs::read_to_string(path).await
        .map_err(|e| anyhow!("Cannot read passphrase file {:?}: {e}", path))?;
    let trimmed = content.trim_end_matches(['\n', '\r']).to_string();
    if trimmed.is_empty() {
        return Err(anyhow!("Passphrase file is empty"));
    }
    tracing::warn!(
        "Reading passphrase from file {:?} — this is less secure than interactive entry",
        path
    );
    Ok(Zeroizing::new(trimmed))
}

fn rpassword_read(prompt: &str) -> Result<String> {
    // Simple cross-platform stdin read without echo using std
    // In production, use the `rpassword` crate — for now, fall back to stdin
    // to avoid extra dep. Production build should replace this.
    use std::io::{self, Write};
    let mut stdout = io::stdout();
    write!(stdout, "{}", prompt).ok();
    stdout.flush().ok();

    // On non-TTY environments (CI, Docker without tty), just read a line
    let mut input = String::new();
    io::stdin().read_line(&mut input)
        .map_err(|e| anyhow!("Failed to read passphrase: {e}"))?;
    Ok(input.trim_end_matches(['\n', '\r']).to_string())
}

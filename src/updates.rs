//! Verificação de nova versão na página de releases do GitHub.
//! Sem biblioteca HTTP: usa o `curl` do sistema (presente no macOS, Linux e Windows 10+),
//! no mesmo espírito do `ssh.rs`, que usa os binários `ssh`/`scp`.

use serde::Deserialize;
use std::process::{Command, Stdio};

pub const REPO_URL: &str = "https://github.com/josepacelli/midnight-rust-commander";
const API_URL: &str = "https://api.github.com/repos/josepacelli/midnight-rust-commander/releases/latest";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// Tag como publicada, por exemplo `v0.1.3`.
    pub tag: String,
    /// Página da release (montada localmente a partir da tag validada).
    pub url: String,
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
}

/// Consulta a última release publicada.
pub fn latest_release() -> Result<ReleaseInfo, String> {
    let out = Command::new("curl")
        .args(["-fsSL", "--max-time", "10", "-H", "Accept: application/vnd.github+json", "-A", "midnight-rust-commander", "--", API_URL])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Não foi possível executar o curl: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() { "Falha ao consultar o GitHub.".into() } else { err });
    }
    parse_release(&out.stdout)
}

fn parse_release(body: &[u8]) -> Result<ReleaseInfo, String> {
    let rel: ApiRelease = serde_json::from_slice(body).map_err(|e| format!("Resposta inválida do GitHub: {e}"))?;
    let tag = rel.tag_name;
    // A tag vira parte de uma URL aberta pelo sistema: aceita só caracteres seguros.
    if tag.is_empty() || !tag.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) {
        return Err("Tag de release inválida.".into());
    }
    let url = format!("{REPO_URL}/releases/tag/{tag}");
    Ok(ReleaseInfo { tag, url })
}

fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let mut it = v.trim().trim_start_matches('v').split('.');
    let major = it.next()?.parse().ok()?;
    let minor = it.next()?.parse().ok()?;
    let patch = it.next()?.split(['-', '+']).next()?.parse().ok()?;
    Some((major, minor, patch))
}

/// Verdadeiro se `latest` for estritamente maior que `current`.
pub fn is_newer(current: &str, latest: &str) -> bool {
    match (parse_version(current), parse_version(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

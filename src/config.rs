//! Configuração salva entre sessões (pastas, favoritos, opções, menu do usuário).

use crate::fsutil;
use crate::panel::{ListMode, SortBy};
use crate::theme::ThemeKind;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const UI_VERSION: u32 = 4;

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct UserMenuItem {
    pub key: String,
    pub name: String,
    pub command: String,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct PanelConfig {
    pub path: Option<PathBuf>,
    pub sort: SortBy,
    pub reverse: bool,
    pub mode: ListMode,
}

impl Default for PanelConfig {
    fn default() -> Self {
        PanelConfig { path: None, sort: SortBy::Name, reverse: false, mode: ListMode::Full }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Config {
    pub left: PanelConfig,
    pub right: PanelConfig,
    pub show_hidden: bool,
    pub theme: ThemeKind,
    pub font_size: f32,
    pub use_trash: bool,
    pub confirm_delete: bool,
    pub confirm_exit: bool,
    pub confirm_overwrite: bool,
    pub lynx_motion: bool,
    pub external_editor: bool,
    pub external_viewer: bool,
    pub save_on_exit: bool,
    /// Verifica nova versão no GitHub ao iniciar.
    pub check_updates: bool,
    pub show_hints: bool,
    pub hotlist: Vec<PathBuf>,
    pub cmd_history: Vec<String>,
    pub user_menu: Vec<UserMenuItem>,
    #[serde(default)]
    pub ssh_profiles: Vec<crate::ssh::SshProfile>,
    #[serde(default = "zero")]
    pub ui_version: u32,
}

fn zero() -> u32 {
    0
}

impl Default for Config {
    fn default() -> Self {
        let home = fsutil::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let mut hotlist = vec![home.clone()];
        for d in ["Desktop", "Documents", "Downloads"] {
            let p = home.join(d);
            if p.is_dir() {
                hotlist.push(p);
            }
        }
        #[cfg(target_os = "macos")]
        hotlist.extend([PathBuf::from("/Applications"), PathBuf::from("/Volumes")]);
        #[cfg(windows)]
        hotlist.push(PathBuf::from("C:\\"));
        #[cfg(not(windows))]
        hotlist.push(PathBuf::from("/"));
        Config {
            left: PanelConfig::default(),
            right: PanelConfig::default(),
            show_hidden: false,
            theme: ThemeKind::Modern,
            font_size: 14.0,
            use_trash: true,
            confirm_delete: true,
            confirm_exit: true,
            confirm_overwrite: true,
            lynx_motion: true,
            external_editor: false,
            external_viewer: false,
            save_on_exit: true,
            check_updates: true,
            show_hints: true,
            hotlist,
            cmd_history: vec![],
            user_menu: default_user_menu(),
            ssh_profiles: vec![],
            ui_version: UI_VERSION,
        }
    }
}

pub fn default_user_menu() -> Vec<UserMenuItem> {
    let item = |k: &str, n: &str, c: &str| UserMenuItem { key: k.into(), name: n.into(), command: c.into() };
    let mut v = vec![];
    #[cfg(target_os = "macos")]
    {
        v.push(item("t", "Abrir Terminal nesta pasta", "open -a Terminal %d"));
        v.push(item("r", "Mostrar no Finder", "open -R %f"));
        v.push(item("q", "Pré-visualizar (Quick Look)", "qlmanage -p %f >/dev/null 2>&1"));
        v.push(item("h", "SHA-256 do arquivo", "shasum -a 256 %f"));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        v.push(item("t", "Abrir terminal nesta pasta", "x-terminal-emulator"));
        v.push(item("r", "Abrir pasta no gerenciador do sistema", "xdg-open %d"));
        v.push(item("h", "SHA-256 do arquivo", "sha256sum %f"));
    }
    #[cfg(windows)]
    {
        v.push(item("t", "Abrir prompt nesta pasta", "start cmd"));
        v.push(item("r", "Mostrar no Explorer", "start \"\" explorer /select,%p"));
        v.push(item("h", "SHA-256 do arquivo", "certutil -hashfile %f SHA256"));
    }
    #[cfg(not(windows))]
    {
        v.push(item("c", "Compactar selecionados (tar.gz)", ":tar.gz"));
        v.push(item("z", "Compactar selecionados (zip)", ":zip"));
        v.push(item("x", "Extrair arquivo compactado", ":extrair"));
        v.push(item("u", "Uso de disco dos selecionados", "du -sh %s"));
        v.push(item("l", "Contar linhas do arquivo", "wc -l %f"));
        v.push(item("g", "Git: status da pasta", "git status"));
        v.push(item("d", "Diferenças entre arquivo e o do outro painel", "diff %f %D/%f"));
    }
    v
}

impl Config {
    fn path() -> PathBuf {
        fsutil::config_dir().join("config.json")
    }

    pub fn load() -> Config {
        let primary = Self::path();
        let legacy = fsutil::legacy_config_dir().join("config.json");
        std::fs::read_to_string(&primary)
            .or_else(|_| std::fs::read_to_string(&legacy))
            .ok()
            .and_then(|s| serde_json::from_str::<Config>(&s).ok())
            .map(Self::migrate_ui)
            .unwrap_or_default()
    }

    fn migrate_ui(mut self) -> Self {
        // Migra só os comandos originais do F2; preserva os personalizados.
        for item in &mut self.user_menu {
            let replacement = match item.command.as_str() {
                "tar czf arquivo.tar.gz %s" => ":tar.gz",
                "zip -r arquivo.zip %s" => ":zip",
                "case %f in *.zip) unzip -o %f;; *) tar xf %f;; esac" => ":extrair",
                _ => continue,
            };
            item.command = replacement.into();
        }
        // Só troca o antigo padrão. Uma escolha salva na versão 4 ou posterior prevalece.
        if self.ui_version < UI_VERSION {
            if self.theme == ThemeKind::Native {
                self.theme = ThemeKind::Modern;
            }
            self.ui_version = UI_VERSION;
        }
        self
    }

    pub fn save(&self) -> Result<(), String> {
        let dir = fsutil::config_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let s = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(Self::path(), s).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moderno_por_padrao_e_migracao_unica() {
        assert_eq!(Config::default().theme, ThemeKind::Modern);
        let load = |json: &str| serde_json::from_str::<Config>(json).unwrap().migrate_ui();
        assert_eq!(load("{}").theme, ThemeKind::Modern);
        let mut cfg = load(r#"{"theme":"Native","ui_version":3,"font_size":17}"#);
        assert_eq!(cfg.theme, ThemeKind::Modern);
        assert_eq!(cfg.ui_version, UI_VERSION);
        assert_eq!(cfg.font_size, 17.0);
        cfg.theme = ThemeKind::Native;
        assert_eq!(load(&serde_json::to_string(&cfg).unwrap()).theme, ThemeKind::Native);
        cfg.theme = ThemeKind::ModernDark;
        assert_eq!(load(&serde_json::to_string(&cfg).unwrap()).theme, ThemeKind::ModernDark);
        assert_eq!(load(r#"{"theme":"Classic","ui_version":3}"#).theme, ThemeKind::Classic);
    }
}

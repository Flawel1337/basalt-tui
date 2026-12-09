//! TOML config: instance list + API-key resolution (`file:` / `env:` / literal).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// One Basalt server to monitor.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstanceConfig {
    pub name: String,
    pub url: String,
    /// Key spec: `file:PATH`, `env:NAME`, or a literal string. `None` = no auth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Config {
    pub instances: Vec<InstanceConfig>,
    /// v3: experts-map glyph style — `"hex"` (default) or `"blocks"`.
    #[serde(default)]
    pub map_glyphs: crate::ui::widgets::MapGlyphs,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            instances: vec![InstanceConfig {
                name: "desktop".into(),
                url: "http://127.0.0.1:8080".into(),
                key: Some("file:~/.config/basalt/api-key".into()),
            }],
            map_glyphs: Default::default(),
        }
    }
}

/// Resolve a key spec into the secret value. The value is never logged.
///
/// Forms: `file:PATH` (read + trim; `~` expands), `env:NAME`, or literal.
/// Returns `Ok(None)` when no key is configured or the source is empty/missing.
pub fn resolve_key(spec: Option<&str>) -> Result<Option<String>> {
    let Some(spec) = spec else {
        return Ok(None);
    };
    if let Some(path) = spec.strip_prefix("file:") {
        let path = expand_tilde(path);
        let value = std::fs::read_to_string(&path)
            .with_context(|| format!("reading api key file {path}"))?
            .trim()
            .to_string();
        if value.is_empty() {
            return Ok(None);
        }
        Ok(Some(value))
    } else if let Some(var) = spec.strip_prefix("env:") {
        Ok(std::env::var(var).ok().filter(|v| !v.is_empty()))
    } else {
        Ok(Some(spec.to_string()))
    }
}

/// Expand a leading `~/` (or bare `~`) to `$HOME`.
pub fn expand_tilde(path: &str) -> String {
    if path == "~" {
        if let Ok(home) = std::env::var("HOME") {
            return home;
        }
        return path.to_string();
    }
    if let Some(rest) = path.strip_prefix("~/") {
        if let Ok(home) = std::env::var("HOME") {
            return format!("{home}/{rest}");
        }
    }
    path.to_string()
}

/// Default config location: `~/.config/basalt-tui/config.toml`.
pub fn default_config_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    Path::new(&home).join(".config/basalt-tui/config.toml")
}

/// Load config from `path`; seeds (and saves) the default config if missing.
pub fn load(path: &Path) -> Result<Config> {
    if !path.exists() {
        let cfg = Config::default();
        save(path, &cfg)?;
        return Ok(cfg);
    }
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading config {}", path.display()))?;
    let cfg: Config =
        toml::from_str(&text).with_context(|| format!("parsing config {}", path.display()))?;
    if cfg.instances.is_empty() {
        anyhow::bail!("config {} has no instances", path.display());
    }
    Ok(cfg)
}

/// Write config as pretty TOML, creating parent directories as needed.
pub fn save(path: &Path, cfg: &Config) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating config dir {}", parent.display()))?;
    }
    let text = toml::to_string_pretty(cfg).context("serializing config")?;
    std::fs::write(path, text).with_context(|| format!("writing config {}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_glyphs_deserializes_both_modes() {
        let cfg: Config = toml::from_str(
            "map_glyphs = \"blocks\"\n[[instances]]\nname = \"a\"\nurl = \"http://a\"",
        )
        .unwrap();
        assert_eq!(cfg.map_glyphs, crate::ui::widgets::MapGlyphs::Blocks);
        // Missing key defaults to hex.
        let cfg: Config =
            toml::from_str("[[instances]]\nname = \"a\"\nurl = \"http://a\"").unwrap();
        assert_eq!(cfg.map_glyphs, crate::ui::widgets::MapGlyphs::Hex);
    }

    #[test]
    fn seed_default_roundtrips() {
        let dir = std::env::temp_dir().join("basalt-tui-cfg-roundtrip");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("config.toml");
        let cfg = load(&path).expect("seed load");
        assert_eq!(cfg, Config::default());
        assert!(path.exists());
        let again = load(&path).expect("reload");
        assert_eq!(again, cfg);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn key_forms_file_env_literal() {
        let dir = std::env::temp_dir().join("basalt-tui-cfg-keys");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let keyfile = dir.join("k");
        std::fs::write(&keyfile, "secret123\n").unwrap();

        let file_form = format!("file:{}", keyfile.display());
        assert_eq!(
            resolve_key(Some(&file_form)).unwrap().as_deref(),
            Some("secret123")
        );

        unsafe { std::env::set_var("BASALT_TUI_TEST_VAR", "envsecret") };
        assert_eq!(
            resolve_key(Some("env:BASALT_TUI_TEST_VAR"))
                .unwrap()
                .as_deref(),
            Some("envsecret")
        );
        assert_eq!(
            resolve_key(Some("env:BASALT_TUI_MISSING_VAR")).unwrap(),
            None
        );

        assert_eq!(
            resolve_key(Some("literal-secret")).unwrap().as_deref(),
            Some("literal-secret")
        );
        assert_eq!(resolve_key(None).unwrap(), None);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tilde_expansion() {
        unsafe { std::env::set_var("HOME", "/home/x") };
        assert_eq!(expand_tilde("~/a/b"), "/home/x/a/b");
        assert_eq!(expand_tilde("~"), "/home/x");
        assert_eq!(expand_tilde("/abs/path"), "/abs/path");
    }
}

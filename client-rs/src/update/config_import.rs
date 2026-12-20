//! Import of the configuration placed next to the installer.

use eyre::{Result, WrapErr};
use std::path::Path;
use tracing::info;

const CONFIG_FILE: &str = "config.yaml";

/// Copies the configuration and certificates found in `source` into
/// `destination`, unless a configuration is already there.
///
/// # Errors
/// Returns an error if a file cannot be read or copied.
pub fn import_config(source: &Path, destination: &Path) -> Result<()> {
    let config = source.join(CONFIG_FILE);
    if destination.join(CONFIG_FILE).exists() || !config.exists() {
        info!("No configuration to import from {}", source.display());
        return Ok(());
    }

    std::fs::create_dir_all(destination)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let name = entry.file_name();
        if name.to_str().is_some_and(is_certificate) {
            std::fs::copy(entry.path(), destination.join(&name))
                .wrap_err_with(|| format!("Failed to import {}", entry.path().display()))?;
        }
    }
    // Last, so that an interrupted import is started over.
    std::fs::copy(config, destination.join(CONFIG_FILE))?;
    Ok(())
}

fn is_certificate(name: &str) -> bool {
    matches!(name, "rootCA.pem" | "public_key.pem")
        || ["_server.pem", "_server.key", "_https.pem", "_https.key"]
            .iter()
            .any(|suffix| name.ends_with(suffix))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(directory: &Path, name: &str, content: &str) {
        std::fs::write(directory.join(name), content).unwrap();
    }

    #[test]
    fn imports_the_configuration_and_certificates_only() {
        let source = tempfile::tempdir().unwrap();
        let destination = tempfile::tempdir().unwrap();
        for name in ["config.yaml", "rootCA.pem", "host_server.key", "notes.txt"] {
            write(source.path(), name, name);
        }

        import_config(source.path(), destination.path()).unwrap();

        for name in ["config.yaml", "rootCA.pem", "host_server.key"] {
            assert!(destination.path().join(name).exists(), "{name}");
        }
        assert!(!destination.path().join("notes.txt").exists());
    }

    #[test]
    fn never_overwrites_an_existing_configuration() {
        let source = tempfile::tempdir().unwrap();
        let destination = tempfile::tempdir().unwrap();
        write(source.path(), "config.yaml", "new");
        write(destination.path(), "config.yaml", "existing");

        import_config(source.path(), destination.path()).unwrap();

        let config = std::fs::read_to_string(destination.path().join("config.yaml")).unwrap();
        assert_eq!(config, "existing");
    }
}

//! Where the tools are and what they inherit, asked from the login shell once: see
//! `lemnos_harness::login_shell`.

use std::path::PathBuf;

use crate::Config;

pub(crate) fn search_path(config: &Config) -> Vec<PathBuf> {
    if let Some(folders) = &config.search_path {
        return folders.clone();
    }
    let found = lemnos_harness::login_shell(
        config.login_shell.as_deref(),
        &config.environment,
        &config.home,
        config.probe_timeout,
    );
    let _ = config.merged.set(found.environment);
    found.search_path
}

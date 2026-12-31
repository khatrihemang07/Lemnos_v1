//! The companion link in front of the dev server's engine, so the device screens work. Tailscale
//! is run only when browsers are asked for, and the address shown to phones is an invented one.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use lemnos_core::Engine;
use lemnos_link::{
    Addresses, Link, LinkConfig, Pace, Tailscale, TailscaleCli, TailscaleError, WebFile, WebFiles,
};

/// The Sandbox's ports: for phones, for the browser listener and for Tailscale's HTTPS.
const APP_PORT: u16 = 47521;
const BROWSER_PORT: u16 = 47522;
const HTTPS_PORT: u16 = 47523;

/// Reports that Tailscale is not installed, whatever this computer has.
struct NoTailscale;

impl Tailscale for NoTailscale {
    fn run(&self, _args: &[&str]) -> Result<String, TailscaleError> {
        Err(TailscaleError::NotInstalled)
    }
}

/// An address kept for documentation, so nothing of this computer shows on the screen.
struct Invented;

impl Addresses for Invented {
    fn current(&self) -> Vec<String> {
        vec!["192.0.2.1".into()]
    }
}

/// The built interface, for browsers that come through Tailscale.
struct Built(PathBuf);

impl WebFiles for Built {
    fn get(&self, path: &str) -> Option<WebFile> {
        let parts = super::safe_parts(path)?;
        let mut file = self.0.clone();
        file.extend(&parts);
        // Symlinks must not lead out of the folder.
        if !file
            .canonicalize()
            .ok()?
            .starts_with(self.0.canonicalize().ok()?)
        {
            return None;
        }
        Some(WebFile {
            content_type: super::content_type(&file).into(),
            body: std::fs::read(&file).ok()?,
        })
    }
}

/// Starts the link and lets it follow the engine's changes. A server on a port the system
/// chose, as in tests, lets it choose the port for phones too. With `browsers`, this Mac's
/// Tailscale serves the built interface there, once browser access is turned on.
pub(super) fn link(
    engine: &Arc<Engine>,
    own_port: bool,
    dist: PathBuf,
    browsers: bool,
) -> io::Result<Arc<Link>> {
    let config = LinkConfig {
        data_dir: engine.data_dir().join("link"),
        sandbox: true,
        app_port: if own_port { 0 } else { APP_PORT },
        browser_port: BROWSER_PORT,
        https_port: HTTPS_PORT,
        web: Arc::new(Built(dist)),
        tailscale: if browsers {
            Arc::new(TailscaleCli::default())
        } else {
            Arc::new(NoTailscale)
        },
        addresses: Arc::new(Invented),
        pace: Pace::default(),
    };
    let link = Link::start(Arc::clone(engine), config).map_err(|e| io::Error::other(e.message))?;
    let follow = Arc::downgrade(&link);
    engine.on_change(move |touched| {
        if let Some(link) = follow.upgrade() {
            link.changed(touched);
        }
    });
    Ok(link)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browsers_get_the_built_files_and_nothing_beside_them() {
        let dir = std::env::temp_dir().join(format!("lemnos-built-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("dist")).unwrap_or_default();
        std::fs::write(dir.join("dist/index.html"), "page").unwrap_or_default();
        std::fs::write(dir.join("secret"), "no").unwrap_or_default();
        let built = Built(dir.join("dist"));
        let page = built.get("/index.html").map(|f| (f.content_type, f.body));
        assert_eq!(
            page,
            Some(("text/html; charset=utf-8".into(), b"page".to_vec()))
        );
        assert!(built.get("/../secret").is_none());
        assert!(built.get("/missing.js").is_none());
        std::fs::remove_dir_all(dir).unwrap_or_default();
    }
}

//! The Mac's host: the engine, with the link in front of it so companions and browsers can reach
//! it.

use std::sync::Arc;

use lemnos_core::api::DEVICE_METHODS;
use lemnos_core::{AppError, Caller, Engine, ErrorCode};
use lemnos_link::{Link, LinkConfig, Pace, SystemAddresses, TailscaleCli};
use serde_json::Value;
use tauri::{AssetResolver, Runtime};

use crate::host_api::{DeviceInfo, Host};
use crate::web::Embedded;

/// Ports for companions, the browser listener and Tailscale's HTTPS. The Sandbox has its own.
const PORTS: (u16, u16, u16) = if crate::SANDBOX {
    (47521, 47522, 47523)
} else {
    (47511, 47512, 47513)
};

/// The engine and, unless it could not start, its link.
pub struct EngineHost {
    engine: Arc<Engine>,
    link: Result<Arc<Link>, AppError>,
}

impl EngineHost {
    /// Starts the link. Lemnos opens without it if it cannot start.
    pub fn new<R: Runtime>(engine: Arc<Engine>, resolver: AssetResolver<R>) -> Self {
        let pace = Pace::default();
        let config = LinkConfig {
            data_dir: engine.data_dir().join("link"),
            sandbox: crate::SANDBOX,
            app_port: PORTS.0,
            browser_port: PORTS.1,
            https_port: PORTS.2,
            web: Arc::new(Embedded::new(resolver)),
            tailscale: Arc::new(TailscaleCli::new(pace.command)),
            addresses: Arc::new(SystemAddresses),
            pace,
        };
        let link = Link::start(Arc::clone(&engine), config);
        if let Err(e) = &link {
            eprintln!("companions cannot connect: {e}");
        }
        Self { engine, link }
    }

    /// The link, if it started.
    pub fn link(&self) -> Option<&Arc<Link>> {
        self.link.as_ref().ok()
    }
}

/// Why Devices has nothing to show.
fn unavailable(why: &AppError) -> AppError {
    AppError {
        code: ErrorCode::Prerequisite,
        message: format!("Devices are not available: {}", why.message),
        details: why.details.clone(),
    }
}

impl Host for EngineHost {
    fn call(&self, method: &str, params: Value) -> Result<Value, AppError> {
        let caller = Caller::here(&self.engine);
        match &self.link {
            Ok(link) => link.dispatch(&caller, method, params),
            Err(why) if DEVICE_METHODS.contains(&method) => Err(unavailable(why)),
            Err(_) => lemnos_core::api::dispatch(&self.engine, &caller, method, params),
        }
    }

    fn device(&self) -> DeviceInfo {
        DeviceInfo {
            heard_at: None,
            platform: "macos",
            name: Caller::here(&self.engine).device,
            role: "engine",
            engine_name: None,
            removed: false,
            can_pair: false,
        }
    }
}

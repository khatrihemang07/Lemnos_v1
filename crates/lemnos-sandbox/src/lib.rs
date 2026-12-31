//! The modules on invented data, and a made-up AI. Never part of a production build.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::PathBuf;
use std::sync::Arc;

use lemnos_chat::Runner;
use lemnos_chat_module::ChatModule;
use lemnos_core::{AiRunner, AppError, Device, Engine, Module, Now, Platform};
use specta::Types;

mod ai_past;
mod sample_ai;
mod sample_chat;
#[cfg(feature = "serve")]
pub mod serve;

pub use sample_ai::SampleAi;
pub use sample_chat::ScriptedRunner;

/// The sample day.
const TODAY: &str = "2026-12-26";
const TIME: &str = "10:20";
const FIRST_LAUNCH: [&str; 1] = ["chat"];

/// The sample day at [`TIME`], in seconds since 1970. The sample clock has no time zone.
const NOW: i64 = 1_798_280_400;

/// The local date and time of a moment on the sample clock.
fn local(seconds: i64) -> String {
    // Howard Hinnant's days-to-date.
    let days = seconds.div_euclid(86_400) + 719_468;
    let rest = seconds.rem_euclid(86_400);
    let era = days.div_euclid(146_097);
    let day = days.rem_euclid(146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let of_year = day - (365 * year + year / 4 - year / 100);
    let shifted = (5 * of_year + 2) / 153;
    let date = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{date:02}T{:02}:{:02}",
        rest / 3600,
        rest / 60 % 60
    )
}

/// What works the Sandbox's chats.
pub enum Chats {
    /// Nothing real: a script, over invented chats that start afresh each time.
    Invented,
    /// The runner given, such as one that starts this Mac's tools.
    Real(Arc<dyn Runner>),
}

/// The Sandbox engine, for any host. It runs on the device itself on every platform.
pub fn engine(
    data_dir: impl Into<PathBuf>,
    platform: Platform,
    version: &str,
    device_name: &str,
    ai: Arc<dyn AiRunner>,
    chats: Chats,
) -> Result<Engine, AppError> {
    let engine = open(data_dir, platform, version, device_name, ai, chats)?;
    start(&engine)?;
    Ok(engine)
}

/// The Sandbox as the apps and the dev server run it: AI, chats, models and accounts are all
/// made up, and there is nothing to hand it that could start a real tool. The host calls
/// [`start`].
pub fn invented(
    data_dir: impl Into<PathBuf>,
    platform: Platform,
    version: &str,
    device_name: &str,
) -> Result<Engine, AppError> {
    let data_dir = data_dir.into();
    // What an earlier build may have asked real tools and kept.
    let _ = std::fs::remove_file(data_dir.join("ai-models.json"));
    let ai = Arc::new(SampleAi::new(PACE));
    open(
        data_dir,
        platform,
        version,
        device_name,
        ai,
        Chats::Invented,
    )
}

/// How long the made-up AI takes over an answer.
const PACE: std::time::Duration = std::time::Duration::from_millis(1500);

/// As [`engine`], with no module started yet: the host calls [`start`].
pub fn open(
    data_dir: impl Into<PathBuf>,
    platform: Platform,
    version: &str,
    device_name: &str,
    ai: Arc<dyn AiRunner>,
    chats: Chats,
) -> Result<Engine, AppError> {
    let data_dir = data_dir.into();
    let (invented, runner): (bool, Arc<dyn Runner>) = match chats {
        Chats::Invented => (true, Arc::new(ScriptedRunner::default())),
        Chats::Real(runner) => (false, runner),
    };
    // The data folder stands in for the home folder, so nothing of the user's is touched.
    let modules: Vec<Box<dyn Module>> = vec![Box::new(ChatModule::new(runner, data_dir.clone()))];
    let device = Device {
        version: version.into(),
        sandbox: true,
        device_name: device_name.into(),
        platform,
        can_be_engine: true,
        capabilities: BTreeSet::new(),
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| Now {
            date: TODAY.into(),
            time: TIME.into(),
        }),
    };
    let engine = Engine::open_with_ai(data_dir, modules, device, ai)?;
    if engine.first_launch() {
        for id in FIRST_LAUNCH {
            if let Err(e) = engine.sample_enable(id) {
                eprintln!("could not turn on a sample module: {e}");
            }
        }
    }
    if invented {
        // Sample data never stops an app from starting.
        if let Err(e) = sample_chat::past(&engine) {
            eprintln!("could not make the invented chats: {e}");
        }
    } else {
        sample_chat::unmark(engine.data_dir());
    }
    Ok(engine)
}

/// Starts the modules and fills in the invented past.
pub fn start(engine: &Engine) -> Result<(), AppError> {
    let mut filled = Ok(());
    engine.start_modules_then(|| {
        // The sample data is in memory and starts afresh with the app, so Activity does too.
        filled = engine
            .sample_activity(Vec::new())
            .and_then(|()| engine.sample_ai_use(&ai_past::past()));
    });
    filled?;
    sample_chat::present(engine)
}

/// Each module's `types.ts`, as (module id, file text).
pub fn bindings() -> Result<Vec<(&'static str, String)>, String> {
    Ok(module_types()?
        .into_iter()
        .map(|(id, text)| (id, lemnos_core::bindings::stamp(&text)))
        .collect())
}

/// Each module's generated `contracts.rs`, as (module id, file text).
pub fn contracts_rs() -> Result<Vec<(&'static str, String)>, String> {
    Ok(module_types()?
        .into_iter()
        .map(|(id, text)| {
            let what = format!("`{id}/types.ts`");
            let constant = (
                id.to_uppercase(),
                what,
                lemnos_core::bindings::contract(&text),
            );
            let constants = [(constant.0.as_str(), constant.1.as_str(), constant.2)];
            (id, lemnos_core::bindings::contracts(&constants))
        })
        .collect())
}

fn module_types() -> Result<Vec<(&'static str, String)>, String> {
    [(
        "chat",
        "Chat",
        lemnos_chat_module::types(Types::default()),
        lemnos_chat_module::QUERIES,
        lemnos_chat_module::ACTS,
    )]
    .into_iter()
    .map(|(id, prefix, types, queries, acts)| {
        let mut out = lemnos_core::bindings::export_module(&types)?;
        out.push_str("\n/** `module_query` names, inputs and results. */\n");
        // Writing to a String cannot fail.
        let _ = writeln!(out, "export type {prefix}Queries = {{");
        for (name, input, result) in queries {
            let _ = writeln!(out, "\t{name}: {{ input: {input}; result: {result} }};");
        }
        out.push_str("};\n\n/** `module_act` names and inputs. Each returns an `Outcome`. */\n");
        let _ = writeln!(out, "export type {prefix}Acts = {{");
        for (name, input) in acts {
            let _ = writeln!(out, "\t{name}: {{ input: {input} }};");
        }
        out.push_str("};\n");
        Ok((id, out))
    })
    .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_sample_clock_reads_as_the_sample_day() {
        assert_eq!(super::local(super::NOW), "2026-12-26T10:20");
        assert_eq!(super::local(super::NOW - 26 * 86_400), "2026-11-30T10:20");
    }
}

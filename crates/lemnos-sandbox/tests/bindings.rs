//! The committed module types must match the Rust types.
// Test helpers may stop the test on the spot.
#![allow(clippy::unwrap_used)]

const UI: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/src/modules");

fn contracts(module: &str) -> String {
    let crates = concat!(env!("CARGO_MANIFEST_DIR"), "/../modules");
    format!("{crates}/{module}/src/contracts.rs")
}

#[test]
fn module_types_are_current() {
    for (module, text) in lemnos_sandbox::contracts_rs().unwrap() {
        let committed = std::fs::read_to_string(contracts(module)).unwrap();
        assert!(
            committed == text,
            "{module}'s contracts.rs is stale: run `make bindings`"
        );
    }
    for (module, text) in lemnos_sandbox::bindings().unwrap() {
        let committed = std::fs::read_to_string(format!("{UI}/{module}/types.ts")).unwrap();
        assert!(committed == text, "{module} is stale: run `make bindings`");
    }
}

#[test]
#[ignore = "writes files; run by `make bindings`"]
fn regenerate_bindings() {
    for (module, text) in lemnos_sandbox::contracts_rs().unwrap() {
        std::fs::write(contracts(module), text).unwrap();
    }
    for (module, text) in lemnos_sandbox::bindings().unwrap() {
        std::fs::create_dir_all(format!("{UI}/{module}")).unwrap();
        std::fs::write(format!("{UI}/{module}/types.ts"), text).unwrap();
    }
}

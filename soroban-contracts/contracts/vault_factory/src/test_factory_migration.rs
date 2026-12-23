//! Tests for VaultFactory schema versioning and migration.

use crate::{tests::setup_factory, VaultFactoryClient};
use soroban_sdk::{testutils::Address as _, Address, Env};

#[test]
fn test_factory_versioning_and_migration() {
    let env = Env::default();
    env.mock_all_auths();
    let (factory_id, admin) = setup_factory(&env);
    let factory = VaultFactoryClient::new(&env, &factory_id);

    // Initially at version 1
    assert_eq!(factory.contract_version(), 1u32);
    assert_eq!(factory.storage_schema_version(), 1u32);

    // Migrate when already up-to-date: should be no-op and not error
    factory.migrate(&admin);
    assert_eq!(factory.storage_schema_version(), 1u32);

    // Verify version guard allows admin functions (e.g., set_defaults)
    let asset = Address::generate(&env);
    let zkme = Address::generate(&env);
    let coop = Address::generate(&env);
    factory.set_defaults(&admin, &asset, &zkme, &coop);
}

// ── #1527 supports_interface / version ──────────────────────────────────────

#[test]
fn test_supports_interface_known_ids_true() {
    use crate::types::{
        INTERFACE_BASE, INTERFACE_FACTORY_DEPLOYER, INTERFACE_FACTORY_REGISTRY, INTERFACE_RBAC,
    };
    let env = Env::default();
    env.mock_all_auths();
    let (factory_id, _admin) = setup_factory(&env);
    let factory = VaultFactoryClient::new(&env, &factory_id);

    for id in [
        INTERFACE_BASE,
        INTERFACE_FACTORY_REGISTRY,
        INTERFACE_FACTORY_DEPLOYER,
        INTERFACE_RBAC,
    ] {
        assert!(factory.supports_interface(&id), "interface {id} must be supported");
    }
    // Pin the published IDs so a renumbering is a deliberate, visible change.
    assert_eq!(
        (INTERFACE_BASE, INTERFACE_RBAC, INTERFACE_FACTORY_REGISTRY, INTERFACE_FACTORY_DEPLOYER),
        (1, 5, 100, 101)
    );
}

#[test]
fn test_supports_interface_unknown_ids_false() {
    let env = Env::default();
    env.mock_all_auths();
    let (factory_id, _admin) = setup_factory(&env);
    let factory = VaultFactoryClient::new(&env, &factory_id);

    for id in [0u32, 2, 4, 6, 99, 102, 1_000, u32::MAX] {
        assert!(!factory.supports_interface(&id), "interface {id} must not be supported");
    }
}

#[test]
fn test_version_matches_crate_version() {
    let env = Env::default();
    env.mock_all_auths();
    let (factory_id, _admin) = setup_factory(&env);
    let factory = VaultFactoryClient::new(&env, &factory_id);

    // `version()` is the on-chain contract version; it is an alias of
    // `contract_version()` and starts at 1 for crate 0.1.x. Bumping either the
    // crate version or the stored contract version must update this test.
    assert_eq!(factory.version(), factory.contract_version());
    assert_eq!(factory.version(), 1u32);
    assert_eq!(env!("CARGO_PKG_VERSION"), "0.1.0");
    let minor: u32 = env!("CARGO_PKG_VERSION_MINOR").parse().unwrap();
    assert_eq!(factory.version(), minor, "contract version tracks the crate minor version");
}

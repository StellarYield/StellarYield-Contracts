//! Authorization and idempotency tests for the `migrate` entry point (#1507).
//!
//! A new vault is created at the current schema version, where `migrate` is a
//! no-op. These tests first write an older version to storage so that there is
//! a migration to run (or to reject).

extern crate std;

use soroban_sdk::{
    symbol_short,
    testutils::{storage::Instance as _, Address as _, Events as _},
    vec, Address, IntoVal, Map, Val,
};

use crate::errors::Error;
use crate::migrations::CURRENT_SCHEMA_VERSION;
use crate::storage::put_storage_schema_version;
use crate::test_helpers::{mint_usdc, setup, setup_with_kyc_bypass, TestContext};

const OLD_VERSION: u32 = CURRENT_SCHEMA_VERSION - 1;

/// Make the vault look like it was last written by the previous schema.
fn downgrade_schema(ctx: &TestContext) {
    ctx.env.as_contract(&ctx.vault_id, || {
        put_storage_schema_version(&ctx.env, OLD_VERSION);
    });
    assert_eq!(ctx.vault().storage_schema_version(), OLD_VERSION);
}

/// Every key and value in the vault's instance storage.
fn instance_state(ctx: &TestContext) -> Map<Val, Val> {
    ctx.env
        .as_contract(&ctx.vault_id, || ctx.env.storage().instance().all())
}

#[test]
fn test_migrate_rejects_non_admin() {
    let ctx = setup();
    let v = ctx.vault();
    downgrade_schema(&ctx);
    let before = instance_state(&ctx);
    let not_admin = soroban_sdk::Error::from_contract_error(Error::NotAdmin as u32);

    // `operator` holds FullOperator, which passes every role check but this one.
    let stranger = Address::generate(&ctx.env);
    for caller in [&stranger, &ctx.operator] {
        assert_eq!(v.try_migrate(caller), Err(Ok(not_admin)));
    }

    assert_eq!(v.storage_schema_version(), OLD_VERSION);
    assert_eq!(instance_state(&ctx), before);
}

/// Naming the admin as `caller` is not enough: the admin must have signed.
#[test]
fn test_migrate_requires_admin_signature() {
    let ctx = setup();
    let v = ctx.vault();
    downgrade_schema(&ctx);

    // Stop mocking authorizations: the admin has signed nothing.
    ctx.env.set_auths(&[]);

    assert!(v.try_migrate(&ctx.admin).is_err());
    assert_eq!(v.storage_schema_version(), OLD_VERSION);
}

#[test]
fn test_migrate_updates_schema_version_and_is_idempotent() {
    let ctx = setup();
    let v = ctx.vault();
    downgrade_schema(&ctx);

    v.migrate(&ctx.admin);
    let events = ctx.env.events().all();
    assert_eq!(
        vec![&ctx.env, events.last().unwrap()],
        vec![
            &ctx.env,
            (
                ctx.vault_id.clone(),
                (
                    symbol_short!("data_mig"),
                    OLD_VERSION,
                    CURRENT_SCHEMA_VERSION
                )
                    .into_val(&ctx.env),
                ().into_val(&ctx.env),
            ),
        ]
    );
    assert_eq!(v.storage_schema_version(), CURRENT_SCHEMA_VERSION);

    // The second call succeeds but writes nothing and emits nothing.
    let migrated = instance_state(&ctx);
    let event_count = ctx.env.events().all().len();
    v.migrate(&ctx.admin);
    assert_eq!(ctx.env.events().all().len(), event_count);
    assert_eq!(instance_state(&ctx), migrated);
    assert_eq!(v.storage_schema_version(), CURRENT_SCHEMA_VERSION);
}

#[test]
fn test_migrate_is_a_no_op_on_a_fresh_vault() {
    let ctx = setup();
    let v = ctx.vault();
    let before = instance_state(&ctx);
    let event_count = ctx.env.events().all().len();

    v.migrate(&ctx.admin);

    assert_eq!(ctx.env.events().all().len(), event_count);
    assert_eq!(instance_state(&ctx), before);
    assert_eq!(v.storage_schema_version(), CURRENT_SCHEMA_VERSION);
}

/// Schema-guarded calls fail on an old schema and work again after `migrate`.
#[test]
fn test_migrate_unblocks_schema_guarded_calls() {
    let ctx = setup_with_kyc_bypass();
    let v = ctx.vault();
    let amount = 1_000_000i128;
    mint_usdc(&ctx.env, &ctx.asset_id, &ctx.user, amount);
    downgrade_schema(&ctx);

    assert_eq!(
        v.try_deposit(&ctx.user, &amount, &ctx.user).err(),
        Some(Ok(soroban_sdk::Error::from_contract_error(
            Error::MigrationRequired as u32
        )))
    );

    v.migrate(&ctx.admin);
    v.deposit(&ctx.user, &amount, &ctx.user);
    assert_eq!(v.balance(&ctx.user), amount);
}

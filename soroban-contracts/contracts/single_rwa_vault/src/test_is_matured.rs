//! Tests for `is_matured` around the maturity timestamp (#1504).

extern crate std;

use soroban_sdk::testutils::Ledger as _;

use crate::errors::Error;
use crate::test_helpers::{mint_usdc, setup_with_kyc_bypass, TestContext};
use crate::VaultState;

const MATURITY: u64 = 1_000_000;

fn set_time(ctx: &TestContext, timestamp: u64) {
    ctx.env.ledger().with_mut(|li| li.timestamp = timestamp);
}

/// Funded and activated vault that matures at `MATURITY`.
fn active_vault() -> TestContext {
    let ctx = setup_with_kyc_bypass();
    let v = ctx.vault();
    v.set_maturity_date(&ctx.admin, &MATURITY);

    let amount = ctx.params.funding_target;
    mint_usdc(&ctx.env, &ctx.asset_id, &ctx.user, amount);
    v.deposit(&ctx.user, &amount, &ctx.user);
    v.activate_vault(&ctx.operator);
    assert_eq!(v.vault_state(), VaultState::Active);
    ctx
}

#[test]
fn test_is_matured_before_at_and_after_maturity_date() {
    let ctx = active_vault();
    let v = ctx.vault();

    for (timestamp, matured) in [
        (MATURITY - 1, false),
        (MATURITY, true),
        (MATURITY + 1, true),
    ] {
        set_time(&ctx, timestamp);
        assert_eq!(v.is_matured(), matured, "at timestamp {timestamp}");
        // The view only reads the clock; it never transitions the vault.
        assert_eq!(v.vault_state(), VaultState::Active);
    }
}

/// `mature_vault` uses the same boundary as `is_matured`.
#[test]
fn test_mature_vault_boundary_agrees_with_is_matured() {
    let ctx = active_vault();
    let v = ctx.vault();

    set_time(&ctx, MATURITY - 1);
    assert!(!v.is_matured());
    assert_eq!(
        v.try_mature_vault(&ctx.operator),
        Err(Ok(soroban_sdk::Error::from_contract_error(
            Error::NotMatured as u32
        )))
    );
    assert_eq!(v.vault_state(), VaultState::Active);

    set_time(&ctx, MATURITY);
    assert!(v.is_matured());
    v.mature_vault(&ctx.operator);
    assert_eq!(v.vault_state(), VaultState::Matured);
    assert!(v.is_matured());
}

/// Once `mature_vault` has run the answer comes from the vault state, so moving
/// the maturity date into the future does not undo it. It stays true once closed.
#[test]
fn test_is_matured_stays_true_after_mature_vault() {
    let ctx = active_vault();
    let v = ctx.vault();

    set_time(&ctx, MATURITY);

    // While Active, a later maturity date does flip the answer back.
    v.set_maturity_date(&ctx.admin, &(MATURITY + 100));
    assert!(!v.is_matured());
    v.set_maturity_date(&ctx.admin, &MATURITY);

    v.mature_vault(&ctx.operator);
    v.set_maturity_date(&ctx.admin, &(MATURITY + 100));
    assert!(v.time_to_maturity() > 0);
    assert!(v.is_matured());

    v.redeem_at_maturity(&ctx.user, &v.balance(&ctx.user), &ctx.user, &ctx.user);
    v.close_vault(&ctx.operator);
    assert_eq!(v.vault_state(), VaultState::Closed);
    assert!(v.is_matured());
}

/// A vault that was never activated is not matured, whatever the clock says.
#[test]
fn test_is_matured_false_while_funding() {
    let ctx = setup_with_kyc_bypass();
    let v = ctx.vault();
    v.set_maturity_date(&ctx.admin, &MATURITY);

    set_time(&ctx, MATURITY + 1);
    assert_eq!(v.vault_state(), VaultState::Funding);
    assert!(!v.is_matured());
}

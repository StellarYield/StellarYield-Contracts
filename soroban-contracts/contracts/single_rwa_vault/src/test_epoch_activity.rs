extern crate std;

use soroban_sdk::{testutils::Address as _, Address, Env};

use crate::test_helpers::{advance_time, mint_usdc, setup_with_kyc_bypass};
use crate::{EpochActivity, SingleRWAVaultClient};

// ─────────────────────────────────────────────────────────────────────────────
// Helpers
// ─────────────────────────────────────────────────────────────────────────────

/// Set funding target to 0 and transition the vault to Active state.
fn activate_vault_zero_target(env: &Env, client: &SingleRWAVaultClient, operator: &Address) {
    client.set_funding_target(operator, &0i128);
    client.activate_vault(operator);
    // Advance one second so timestamp-sensitive paths don't hit edge cases.
    advance_time(env, 1);
}

/// Distribute `amount` yield into the vault (mints asset to operator first).
fn distribute_yield(
    env: &Env,
    client: &SingleRWAVaultClient,
    asset_id: &Address,
    operator: &Address,
    amount: i128,
) {
    mint_usdc(env, asset_id, operator, amount);
    client.distribute_yield(operator, &amount);
}

// ─────────────────────────────────────────────────────────────────────────────
// Deposit / mint activity (#122)
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_epoch_activity_tracks_single_deposit() {
    let ctx = setup_with_kyc_bypass();
    let e = &ctx.env;
    let client = SingleRWAVaultClient::new(e, &ctx.vault_id);

    // min_deposit = 1_000_000 in default setup
    mint_usdc(e, &ctx.asset_id, &ctx.user, 1_000_000);
    client.deposit(&ctx.user, &1_000_000i128, &ctx.user);

    let act = client.get_epoch_activity(&0u32);
    assert_eq!(act.deposits_count, 1);
    assert_eq!(act.deposits_volume, 1_000_000);
    assert_eq!(act.new_investors, 1);

    let lifetime = client.get_lifetime_activity();
    assert_eq!(lifetime.deposits_count, 1);
    assert_eq!(lifetime.deposits_volume, 1_000_000);
    assert_eq!(lifetime.new_investors, 1);
}

#[test]
fn test_epoch_activity_second_deposit_not_new_investor() {
    let ctx = setup_with_kyc_bypass();
    let e = &ctx.env;
    let client = SingleRWAVaultClient::new(e, &ctx.vault_id);

    mint_usdc(e, &ctx.asset_id, &ctx.user, 2_000_000);
    client.deposit(&ctx.user, &1_000_000i128, &ctx.user);
    client.deposit(&ctx.user, &1_000_000i128, &ctx.user);

    let act = client.get_epoch_activity(&0u32);
    assert_eq!(act.deposits_count, 2);
    assert_eq!(act.deposits_volume, 2_000_000);
    assert_eq!(
        act.new_investors, 1,
        "second deposit must not count as new investor"
    );
}

#[test]
fn test_epoch_activity_new_investor_per_unique_user() {
    let ctx = setup_with_kyc_bypass();
    let e = &ctx.env;
    let client = SingleRWAVaultClient::new(e, &ctx.vault_id);
    let user2 = Address::generate(e);

    mint_usdc(e, &ctx.asset_id, &ctx.user, 1_000_000);
    mint_usdc(e, &ctx.asset_id, &user2, 1_000_000);
    client.deposit(&ctx.user, &1_000_000i128, &ctx.user);
    client.deposit(&user2, &1_000_000i128, &user2);

    let act = client.get_epoch_activity(&0u32);
    assert_eq!(act.deposits_count, 2);
    assert_eq!(
        act.new_investors, 2,
        "each first-time depositor is a new investor"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Withdrawal / redeem activity
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_epoch_activity_tracks_partial_withdrawal() {
    let ctx = setup_with_kyc_bypass();
    let e = &ctx.env;
    let client = SingleRWAVaultClient::new(e, &ctx.vault_id);

    mint_usdc(e, &ctx.asset_id, &ctx.user, 2_000_000);
    client.deposit(&ctx.user, &2_000_000i128, &ctx.user);
    activate_vault_zero_target(e, &client, &ctx.operator);

    client.withdraw(&ctx.user, &1_000_000i128, &ctx.user, &ctx.user);

    let act = client.get_epoch_activity(&0u32);
    assert_eq!(act.withdrawals_count, 1);
    assert_eq!(act.withdrawals_volume, 1_000_000);
    assert_eq!(
        act.exiting_investors, 0,
        "partial withdrawal is not an exit"
    );
}

#[test]
fn test_epoch_activity_exiting_investor_on_full_redeem() {
    let ctx = setup_with_kyc_bypass();
    let e = &ctx.env;
    let client = SingleRWAVaultClient::new(e, &ctx.vault_id);

    mint_usdc(e, &ctx.asset_id, &ctx.user, 1_000_000);
    client.deposit(&ctx.user, &1_000_000i128, &ctx.user);
    activate_vault_zero_target(e, &client, &ctx.operator);

    let shares = client.balance(&ctx.user);
    client.redeem(&ctx.user, &shares, &ctx.user, &ctx.user);

    let act = client.get_epoch_activity(&0u32);
    assert_eq!(act.withdrawals_count, 1);
    assert_eq!(
        act.exiting_investors, 1,
        "full redemption must count as exiting investor"
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Transfer activity
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_epoch_activity_tracks_transfer() {
    let ctx = setup_with_kyc_bypass();
    let e = &ctx.env;
    let client = SingleRWAVaultClient::new(e, &ctx.vault_id);
    let recipient = Address::generate(e);

    mint_usdc(e, &ctx.asset_id, &ctx.user, 2_000_000);
    client.deposit(&ctx.user, &2_000_000i128, &ctx.user);

    // Disable transfer KYC so the recipient doesn't need KYC approval.
    client.set_transfer_requires_kyc(&ctx.admin, &false);
    client.transfer(&ctx.user, &recipient, &1_000_000i128);

    let act = client.get_epoch_activity(&0u32);
    assert_eq!(act.transfers_count, 1);
    assert_eq!(act.transfers_volume, 1_000_000);
}

// ─────────────────────────────────────────────────────────────────────────────
// Yield claim activity
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_epoch_activity_tracks_yield_claim() {
    let ctx = setup_with_kyc_bypass();
    let e = &ctx.env;
    let client = SingleRWAVaultClient::new(e, &ctx.vault_id);

    mint_usdc(e, &ctx.asset_id, &ctx.user, 1_000_000);
    client.deposit(&ctx.user, &1_000_000i128, &ctx.user);
    activate_vault_zero_target(e, &client, &ctx.operator);

    distribute_yield(e, &client, &ctx.asset_id, &ctx.operator, 100_000);
    advance_time(e, 1);

    let claimed = client.claim_yield(&ctx.user);
    assert!(claimed > 0);

    let epoch = client.current_epoch();
    let act = client.get_epoch_activity(&epoch);
    assert_eq!(act.yield_claims_count, 1);
    assert_eq!(act.yield_claims_volume, claimed);

    let lifetime = client.get_lifetime_activity();
    assert_eq!(lifetime.yield_claims_count, 1);
    assert_eq!(lifetime.yield_claims_volume, claimed);
}

// ─────────────────────────────────────────────────────────────────────────────
// Lifetime accumulation across multiple epochs
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_lifetime_activity_accumulates_across_epochs() {
    let ctx = setup_with_kyc_bypass();
    let e = &ctx.env;
    let client = SingleRWAVaultClient::new(e, &ctx.vault_id);

    mint_usdc(e, &ctx.asset_id, &ctx.user, 1_000_000);
    client.deposit(&ctx.user, &1_000_000i128, &ctx.user);
    activate_vault_zero_target(e, &client, &ctx.operator);

    // Epoch 1 yield claim.
    distribute_yield(e, &client, &ctx.asset_id, &ctx.operator, 50_000);
    advance_time(e, 1);
    let claimed1 = client.claim_yield(&ctx.user);

    // Epoch 2 yield claim.
    distribute_yield(e, &client, &ctx.asset_id, &ctx.operator, 50_000);
    advance_time(e, 1);
    let claimed2 = client.claim_yield(&ctx.user);

    let lifetime = client.get_lifetime_activity();
    assert_eq!(lifetime.deposits_count, 1);
    assert_eq!(lifetime.deposits_volume, 1_000_000);
    assert_eq!(lifetime.yield_claims_count, 2);
    assert_eq!(lifetime.yield_claims_volume, claimed1 + claimed2);
}

// ─────────────────────────────────────────────────────────────────────────────
// Zero-activity epoch returns zeroed struct
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_get_epoch_activity_returns_zero_for_inactive_epoch() {
    let ctx = setup_with_kyc_bypass();
    let e = &ctx.env;
    let client = SingleRWAVaultClient::new(e, &ctx.vault_id);

    let act = client.get_epoch_activity(&99u32);
    assert_eq!(act.deposits_count, 0);
    assert_eq!(act.deposits_volume, 0);
    assert_eq!(act.withdrawals_count, 0);
    assert_eq!(act.yield_claims_count, 0);
    assert_eq!(act.new_investors, 0);
}

#[test]
fn test_get_lifetime_activity_returns_zero_before_any_ops() {
    let ctx = setup_with_kyc_bypass();
    let e = &ctx.env;
    let client = SingleRWAVaultClient::new(e, &ctx.vault_id);

    let act = client.get_lifetime_activity();
    assert_eq!(act.deposits_count, 0);
    assert_eq!(act.withdrawals_count, 0);
    assert_eq!(act.transfers_count, 0);
    assert_eq!(act.yield_claims_count, 0);
    assert_eq!(act.redemptions_count, 0);
}

#[test]
fn test_last_interaction_epoch_getter_defaults_and_updates() {
    let ctx = setup_with_kyc_bypass();
    let e = &ctx.env;
    let client = SingleRWAVaultClient::new(e, &ctx.vault_id);

    // No interaction yet -> defaults to epoch 0.
    assert_eq!(client.last_interaction_epoch(&ctx.user), 0);

    mint_usdc(e, &ctx.asset_id, &ctx.user, 1_000_000);
    client.deposit(&ctx.user, &1_000_000i128, &ctx.user);

    // Deposit records interaction in current epoch.
    assert_eq!(
        client.last_interaction_epoch(&ctx.user),
        client.current_epoch()
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Every lifetime counter after every action type (#1515)
// ─────────────────────────────────────────────────────────────────────────────

/// Compare all twelve lifetime counters, so a step that touches a counter it
/// should not is caught as well as one that misses its own.
fn assert_lifetime(client: &SingleRWAVaultClient, expected: &EpochActivity, step: &str) {
    let actual = client.get_lifetime_activity();
    assert_eq!(
        std::format!("{actual:?}"),
        std::format!("{expected:?}"),
        "lifetime activity after {step}"
    );
}

#[test]
fn test_lifetime_activity_all_counters_after_each_action() {
    let ctx = setup_with_kyc_bypass();
    let e = &ctx.env;
    let client = SingleRWAVaultClient::new(e, &ctx.vault_id);
    let alice = ctx.user.clone();
    let bob = Address::generate(e);

    let mut expected = EpochActivity::zero();
    assert_lifetime(&client, &expected, "construction");

    // ── Deposits: `deposit` and `mint` share the deposit counters ────────────
    mint_usdc(e, &ctx.asset_id, &alice, 10_000_000);
    client.deposit(&alice, &10_000_000i128, &alice);
    expected.deposits_count = 1;
    expected.deposits_volume = 10_000_000;
    expected.new_investors = 1;
    assert_lifetime(&client, &expected, "deposit");

    mint_usdc(e, &ctx.asset_id, &bob, 5_000_000);
    let minted_assets = client.mint(&bob, &5_000_000i128, &bob);
    expected.deposits_count = 2;
    expected.deposits_volume += minted_assets;
    expected.new_investors = 2;
    assert_lifetime(&client, &expected, "mint");

    activate_vault_zero_target(e, &client, &ctx.operator);
    assert_lifetime(&client, &expected, "activation");

    // ── Transfer ─────────────────────────────────────────────────────────────
    client.transfer(&alice, &bob, &1_000_000i128);
    expected.transfers_count = 1;
    expected.transfers_volume = 1_000_000;
    assert_lifetime(&client, &expected, "transfer");

    // ── Withdrawals: `withdraw` and `redeem` share the withdrawal counters ───
    client.withdraw(&alice, &2_000_000i128, &alice, &alice);
    expected.withdrawals_count = 1;
    expected.withdrawals_volume = 2_000_000;
    assert_lifetime(&client, &expected, "withdraw");

    let redeemed_assets = client.redeem(&bob, &1_000_000i128, &bob, &bob);
    expected.withdrawals_count = 2;
    expected.withdrawals_volume += redeemed_assets;
    assert_lifetime(&client, &expected, "redeem");

    // ── Yield claims: distributing alone counts nothing ──────────────────────
    distribute_yield(e, &client, &ctx.asset_id, &ctx.operator, 1_200_000);
    assert_lifetime(&client, &expected, "yield distribution");

    let claimed = client.claim_yield(&alice);
    assert!(claimed > 0);
    expected.yield_claims_count = 1;
    expected.yield_claims_volume = claimed;
    assert_lifetime(&client, &expected, "claim_yield");

    let claimed = client.claim_yield_for_epoch(&bob, &1u32);
    assert!(claimed > 0);
    expected.yield_claims_count = 2;
    expected.yield_claims_volume += claimed;
    assert_lifetime(&client, &expected, "claim_yield_for_epoch");

    // ── Early redemption: counted when processed, net of the fee ─────────────
    let early_shares = 1_500_000i128;
    let preview = client.estimate_early_redemption_fee(&early_shares);
    assert!(preview.fee_amount > 0);
    let request_id = client.request_early_redemption(&alice, &early_shares);
    assert_lifetime(&client, &expected, "early redemption request");

    client.process_early_redemption(&ctx.operator, &request_id);
    expected.redemptions_count = 1;
    expected.redemptions_volume = preview.net_assets;
    assert_lifetime(&client, &expected, "early redemption processing");

    // ── Redemption at maturity: also auto-claims Bob's epoch 2 yield ─────────
    distribute_yield(e, &client, &ctx.asset_id, &ctx.operator, 600_000);
    let pending = client.pending_yield(&bob);
    assert!(pending > 0);

    let until_maturity = client.time_to_maturity();
    advance_time(e, until_maturity);
    client.mature_vault(&ctx.operator);
    assert_lifetime(&client, &expected, "maturity");

    let paid_out = client.redeem_at_maturity(&bob, &client.balance(&bob), &bob, &bob);
    expected.redemptions_count = 2;
    expected.redemptions_volume += paid_out;
    expected.yield_claims_count = 3;
    expected.yield_claims_volume += pending;
    expected.exiting_investors = 1;
    assert_lifetime(&client, &expected, "redeem_at_maturity");
}

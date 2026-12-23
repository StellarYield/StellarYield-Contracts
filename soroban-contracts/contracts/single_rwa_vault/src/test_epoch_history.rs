//! Tests for historical epoch data query functions (#108).

extern crate std;

use soroban_sdk::testutils::Address as _;
use soroban_sdk::Address;

use crate::test_helpers::{advance_time, mint_usdc, setup_with_kyc_bypass};

fn activate_and_fund(amount: i128) -> crate::test_helpers::TestContext {
    let ctx = setup_with_kyc_bypass();
    // Lower the funding target to exactly `amount` so activation succeeds.
    ctx.vault().set_funding_target(&ctx.operator, &amount);
    mint_usdc(&ctx.env, &ctx.asset_id, &ctx.user, amount * 2);
    mint_usdc(&ctx.env, &ctx.asset_id, &ctx.operator, amount * 10);
    ctx.vault().deposit(&ctx.user, &amount, &ctx.user);
    ctx.vault().activate_vault(&ctx.operator);
    ctx
}

fn distribute(ctx: &crate::test_helpers::TestContext, amount: i128) {
    mint_usdc(&ctx.env, &ctx.asset_id, &ctx.operator, amount);
    ctx.vault().distribute_yield(&ctx.operator, &amount);
}

#[test]
fn test_get_epoch_data_basic() {
    let ctx = activate_and_fund(1_000_000);
    advance_time(&ctx.env, 100);
    distribute(&ctx, 50_000);

    let data = ctx.vault().get_epoch_data(&1u32);
    assert_eq!(data.epoch, 1);
    assert_eq!(data.yield_amount, 50_000);
    assert_eq!(data.total_shares, 1_000_000);
    // yield_per_share = 50_000 * 1_000_000 / 1_000_000 = 50_000
    assert_eq!(data.yield_per_share, 50_000);
    assert!(data.timestamp > 0);
}

#[test]
fn test_get_epoch_data_zero_shares() {
    let ctx = setup_with_kyc_bypass();
    // Manually activate without depositing to get an epoch with zero total_shares
    // Instead, just check epoch 0 (never distributed)
    let data = ctx.vault().get_epoch_data(&0u32);
    assert_eq!(data.yield_amount, 0);
    assert_eq!(data.total_shares, 0);
    assert_eq!(data.yield_per_share, 0);
}

#[test]
fn test_get_epoch_range_multiple_epochs() {
    let ctx = activate_and_fund(1_000_000);
    advance_time(&ctx.env, 100);
    distribute(&ctx, 10_000);
    advance_time(&ctx.env, 100);
    distribute(&ctx, 20_000);
    advance_time(&ctx.env, 100);
    distribute(&ctx, 30_000);

    let range = ctx.vault().get_epoch_range(&1u32, &3u32);
    assert_eq!(range.len(), 3);
    assert_eq!(range.get(0).unwrap().yield_amount, 10_000);
    assert_eq!(range.get(1).unwrap().yield_amount, 20_000);
    assert_eq!(range.get(2).unwrap().yield_amount, 30_000);
}

#[test]
fn test_get_epoch_range_clamps_to_current_epoch() {
    let ctx = activate_and_fund(1_000_000);
    distribute(&ctx, 10_000);
    // Request epochs 1..5 but only epoch 1 exists
    let range = ctx.vault().get_epoch_range(&1u32, &5u32);
    assert_eq!(range.len(), 1);
    assert_eq!(range.get(0).unwrap().epoch, 1);
}

#[test]
#[should_panic]
fn test_get_epoch_range_exceeds_max_batch() {
    let ctx = activate_and_fund(1_000_000);
    // Distribute 51 epochs
    for _ in 0..51 {
        distribute(&ctx, 1_000);
    }
    // Requesting 51 epochs should panic
    ctx.vault().get_epoch_range(&1u32, &51u32);
}

#[test]
fn test_get_yield_summary_empty() {
    let ctx = setup_with_kyc_bypass();
    let summary = ctx.vault().get_yield_summary();
    assert_eq!(summary.total_epochs, 0);
    assert_eq!(summary.total_yield_distributed, 0);
    assert_eq!(summary.average_yield_per_epoch, 0);
    assert_eq!(summary.earliest_epoch, 0);
    assert_eq!(summary.latest_epoch, 0);
}

#[test]
fn test_get_yield_summary_after_epochs() {
    let ctx = activate_and_fund(1_000_000);
    distribute(&ctx, 10_000);
    distribute(&ctx, 20_000);
    distribute(&ctx, 30_000);

    let summary = ctx.vault().get_yield_summary();
    assert_eq!(summary.total_epochs, 3);
    assert_eq!(summary.total_yield_distributed, 60_000);
    assert_eq!(summary.average_yield_per_epoch, 20_000);
    assert_eq!(summary.latest_epoch_yield, 30_000);
    assert_eq!(summary.earliest_epoch, 1);
    assert_eq!(summary.latest_epoch, 3);
}

#[test]
fn test_get_user_yield_history() {
    let ctx = activate_and_fund(1_000_000);
    distribute(&ctx, 10_000);
    distribute(&ctx, 20_000);

    let history = ctx.vault().get_user_yield_history(&ctx.user, &1u32, &2u32);
    assert_eq!(history.len(), 2);

    let h0 = history.get(0).unwrap();
    assert_eq!(h0.epoch, 1);
    assert_eq!(h0.user_shares, 1_000_000);
    assert_eq!(h0.yield_earned, 10_000);
    assert!(!h0.claimed);

    let h1 = history.get(1).unwrap();
    assert_eq!(h1.epoch, 2);
    assert_eq!(h1.yield_earned, 20_000);
    assert!(!h1.claimed);
}

#[test]
fn test_get_user_yield_history_after_claim() {
    let ctx = activate_and_fund(1_000_000);
    distribute(&ctx, 10_000);
    distribute(&ctx, 20_000);

    // Claim epoch 1 only
    ctx.vault().claim_yield_for_epoch(&ctx.user, &1u32);

    let history = ctx.vault().get_user_yield_history(&ctx.user, &1u32, &2u32);
    assert!(history.get(0).unwrap().claimed);
    assert!(!history.get(1).unwrap().claimed);
}

// ─── #1510: get_user_yield_history claimed / unclaimed / skipped epochs ─────

/// History entries carry the correct epoch, amount and claimed flag across
/// claimed, unclaimed and skipped (zero-share) epochs.
#[test]
fn test_get_user_yield_history_claimed_unclaimed_skipped() {
    let ctx = activate_and_fund(1_000_000);

    // Epoch 1 — skipped by user2 (no shares yet)
    distribute(&ctx, 10_000);

    let user2 = Address::generate(&ctx.env);
    mint_usdc(&ctx.env, &ctx.asset_id, &user2, 1_000_000);
    ctx.vault().deposit(&user2, &1_000_000i128, &user2);

    // Epoch 2 — user2 holds shares alongside the original user
    distribute(&ctx, 30_000);

    // Claim epoch 1 only for the original user
    ctx.vault().claim_yield_for_epoch(&ctx.user, &1u32);

    let history = ctx.vault().get_user_yield_history(&ctx.user, &1u32, &2u32);
    assert_eq!(history.len(), 2);

    let h0 = history.get(0).unwrap();
    assert_eq!(h0.epoch, 1);
    assert_eq!(h0.yield_earned, 10_000);
    assert!(h0.claimed);

    let h1 = history.get(1).unwrap();
    assert_eq!(h1.epoch, 2);
    // user holds 1_000_000 of 2_000_000 total shares: 30_000 / 2 = 15_000
    assert_eq!(h1.yield_earned, 15_000);
    assert!(!h1.claimed);

    // user2 skipped epoch 1: entry still present with zero shares and amount
    let history2 = ctx.vault().get_user_yield_history(&user2, &1u32, &2u32);
    assert_eq!(history2.len(), 2);

    let h0b = history2.get(0).unwrap();
    assert_eq!(h0b.epoch, 1);
    assert_eq!(h0b.user_shares, 0);
    assert_eq!(h0b.yield_earned, 0);
    assert!(!h0b.claimed);

    let h1b = history2.get(1).unwrap();
    assert_eq!(h1b.epoch, 2);
    assert_eq!(h1b.user_shares, 1_000_000);
    // user2 holds 1_000_000 of 2_000_000 total shares: 30_000 / 2 = 15_000
    assert_eq!(h1b.yield_earned, 15_000);
    assert!(!h1b.claimed);
}

/// A user with no yield history gets an empty result.
#[test]
fn test_get_user_yield_history_empty_for_user_without_history() {
    // No distributions have happened, so no epochs exist to report.
    let ctx = setup_with_kyc_bypass();
    let history = ctx.vault().get_user_yield_history(&ctx.user, &1u32, &2u32);
    assert_eq!(history.len(), 0);
}

// ─── #1511: get_yield_summary totals ─────────────────────────────────────────

/// Summary totals agree with total_yield_distributed and total_yield_claimed
/// after several distributions and a partial claim.
#[test]
fn test_get_yield_summary_totals_match_accounting() {
    let ctx = activate_and_fund(1_000_000);
    distribute(&ctx, 10_000);
    distribute(&ctx, 20_000);
    distribute(&ctx, 30_000);

    let summary = ctx.vault().get_yield_summary();
    assert_eq!(summary.total_epochs, 3);
    assert_eq!(summary.total_yield_distributed, 60_000);
    assert_eq!(summary.total_yield_distributed, ctx.vault().total_yield_distributed());
    assert_eq!(summary.total_yield_distributed, ctx.vault().total_yield_claimed(&ctx.user) + ctx.vault().pending_yield(&ctx.user));

    // Partial claim: epoch 1 only
    ctx.vault().claim_yield_for_epoch(&ctx.user, &1u32);

    let summary = ctx.vault().get_yield_summary();
    assert_eq!(summary.total_yield_distributed, ctx.vault().total_yield_distributed());
    assert_eq!(ctx.vault().total_yield_claimed(&ctx.user), 10_000);
    // Distributed total still covers claimed plus remaining pending yield.
    assert_eq!(summary.total_yield_distributed, ctx.vault().total_yield_claimed(&ctx.user) + ctx.vault().pending_yield(&ctx.user));
}

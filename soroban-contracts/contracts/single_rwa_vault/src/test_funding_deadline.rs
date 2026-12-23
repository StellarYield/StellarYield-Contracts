//! Tests for funding_deadline, cancel_funding, and refund (issue #31).

extern crate std;

use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, Env, String,
};

use crate::{InitParams, SingleRWAVault, SingleRWAVaultClient, VaultState};

use crate::test_helpers::{AlwaysApproveZkme, MockUsdc, MockUsdcClient};

// ─────────────────────────────────────────────────────────────────────────────
// Test context with configurable funding_deadline and no deposit cap
// ─────────────────────────────────────────────────────────────────────────────

struct Ctx {
    env: Env,
    vault_id: Address,
    asset_id: Address,
    admin: Address,
    user: Address,
}

impl Ctx {
    fn vault(&self) -> SingleRWAVaultClient<'_> {
        SingleRWAVaultClient::new(&self.env, &self.vault_id)
    }
    fn asset(&self) -> MockUsdcClient<'_> {
        MockUsdcClient::new(&self.env, &self.asset_id)
    }
}

/// Deploy a fresh vault with the given `funding_deadline`.
/// Funding target = 100 USDC; max_deposit_per_user = 0 (unlimited).
fn deploy(funding_deadline: u64) -> Ctx {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let user = Address::generate(&env);
    let cooperator = Address::generate(&env);

    let asset_id = env.register(MockUsdc, ());
    let kyc_id = env.register(AlwaysApproveZkme, ());

    let params = InitParams {
        max_investors: 0u32,
        asset: asset_id.clone(),
        share_name: String::from_str(&env, "StellarYield Bond Share"),
        share_symbol: String::from_str(&env, "syBOND"),
        share_decimals: 6u32,
        admin: admin.clone(),
        zkme_verifier: kyc_id.clone(),
        cooperator: cooperator.clone(),
        funding_target: 100_000_000i128, // 100 USDC
        maturity_date: 9_999_999_999u64,
        funding_deadline,
        min_deposit: 1_000_000i128,  // 1 USDC
        max_deposit_per_user: 0i128, // unlimited
        early_redemption_fee_bps: 200u32,
        operator_fee_bps: 0u32,
        rwa_name: String::from_str(&env, "US Treasury Bond 2026"),
        rwa_symbol: String::from_str(&env, "USTB26"),
        rwa_document_uri: String::from_str(&env, "https://example.com/ustb26"),
        rwa_category: String::from_str(&env, "Government Bond"),
        expected_apy: 500u32,
        timelock_delay: 172800u64, // 48 hours
        yield_vesting_period: 0u64,
        lock_up_period: 0u64,
    };

    let vault_id = env.register(SingleRWAVault, (params,));
    Ctx {
        env,
        vault_id,
        asset_id,
        admin,
        user,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Test: funding_deadline is stored and queryable at construction
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_funding_deadline_stored_at_construction() {
    let deadline = 1_700_000_000u64;
    let ctx = deploy(deadline);
    assert_eq!(ctx.vault().funding_deadline(), deadline);
}

// ─────────────────────────────────────────────────────────────────────────────
// Test: zero deadline means "no deadline" — activate_vault is unaffected
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_zero_deadline_means_no_deadline() {
    let ctx = deploy(0);
    let vault = ctx.vault();

    ctx.asset().mint(&ctx.user, &100_000_000i128);
    vault.deposit(&ctx.user, &100_000_000i128, &ctx.user);

    // Large timestamp advance — deadline = 0 should not block activation
    ctx.env.ledger().with_mut(|li| li.timestamp = 9_999_999u64);
    vault.activate_vault(&ctx.admin);
    assert_eq!(vault.vault_state(), VaultState::Active);
}

// ─────────────────────────────────────────────────────────────────────────────
// Test: activate_vault succeeds before deadline when target is met
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_activate_vault_succeeds_before_deadline() {
    let ctx = deploy(9_999_999_999u64);
    let vault = ctx.vault();

    ctx.asset().mint(&ctx.user, &100_000_000i128);
    vault.deposit(&ctx.user, &100_000_000i128, &ctx.user);

    vault.activate_vault(&ctx.admin);
    assert_eq!(vault.vault_state(), VaultState::Active);
}

// ─────────────────────────────────────────────────────────────────────────────
// Boundary: timestamp == funding_deadline (#173)
// Contract: activate uses `now > deadline`; cancel uses `now <= deadline` → not passed.
// ─────────────────────────────────────────────────────────────────────────────

/// When `ledger.timestamp == funding_deadline`, activation still succeeds (deadline has not
/// strictly passed).
#[test]
fn test_activate_vault_succeeds_at_exact_funding_deadline() {
    let deadline = 5_000u64;
    let ctx = deploy(deadline);
    let vault = ctx.vault();

    ctx.asset().mint(&ctx.user, &100_000_000i128);
    vault.deposit(&ctx.user, &100_000_000i128, &ctx.user);

    ctx.env.ledger().with_mut(|li| li.timestamp = deadline);
    assert_eq!(ctx.env.ledger().timestamp(), deadline);

    vault.activate_vault(&ctx.admin);
    assert_eq!(vault.vault_state(), VaultState::Active);
}

/// When `ledger.timestamp == funding_deadline`, cancel_funding still fails — the deadline is
/// treated as inclusive on the "not yet passed" side (`now <= deadline` panics).
#[test]
#[should_panic]
fn test_cancel_funding_fails_at_exact_funding_deadline() {
    let deadline = 5_000u64;
    let ctx = deploy(deadline);
    let vault = ctx.vault();

    ctx.asset().mint(&ctx.user, &10_000_000i128);
    vault.deposit(&ctx.user, &10_000_000i128, &ctx.user);

    ctx.env.ledger().with_mut(|li| li.timestamp = deadline);
    vault.cancel_funding(&ctx.admin);
}

// ─────────────────────────────────────────────────────────────────────────────
// Test: activate_vault fails after deadline  (Error::FundingDeadlinePassed = 16)
// ─────────────────────────────────────────────────────────────────────────────

#[test]
#[should_panic]
fn test_activate_vault_fails_after_deadline() {
    let deadline = 1_000u64;
    let ctx = deploy(deadline);
    let vault = ctx.vault();

    ctx.asset().mint(&ctx.user, &100_000_000i128);
    vault.deposit(&ctx.user, &100_000_000i128, &ctx.user);

    // Advance past deadline then attempt activation.
    ctx.env.ledger().with_mut(|li| li.timestamp = deadline + 1);
    vault.activate_vault(&ctx.admin); // must panic with Error #16
}

// ─────────────────────────────────────────────────────────────────────────────
// Test: cancel_funding fails before deadline  (Error::FundingDeadlineNotPassed = 17)
// ─────────────────────────────────────────────────────────────────────────────

#[test]
#[should_panic]
fn test_cancel_funding_fails_before_deadline() {
    let ctx = deploy(9_999_999_999u64); // deadline far in the future
    ctx.asset().mint(&ctx.user, &10_000_000i128);
    ctx.vault().deposit(&ctx.user, &10_000_000i128, &ctx.user);
    ctx.vault().cancel_funding(&ctx.admin); // must panic with Error #17
}

// ─────────────────────────────────────────────────────────────────────────────
// Test: cancel_funding with zero deadline also fails  (no deadline configured)
// ─────────────────────────────────────────────────────────────────────────────

#[test]
#[should_panic]
fn test_cancel_funding_fails_when_no_deadline() {
    let ctx = deploy(0); // deadline = 0 means "no deadline"
    ctx.vault().cancel_funding(&ctx.admin);
}

// ─────────────────────────────────────────────────────────────────────────────
// Test: cancel_funding fails when funding target IS met after deadline
// (Error::FundingTargetNotMet = 10 re-used to mean "target was met, can't cancel")
// ─────────────────────────────────────────────────────────────────────────────

#[test]
#[should_panic]
fn test_cancel_funding_fails_when_target_met() {
    let deadline = 1_000u64;
    let ctx = deploy(deadline);
    let vault = ctx.vault();

    // Meet the funding target.
    ctx.asset().mint(&ctx.user, &100_000_000i128);
    vault.deposit(&ctx.user, &100_000_000i128, &ctx.user);

    ctx.env.ledger().with_mut(|li| li.timestamp = deadline + 1);
    vault.cancel_funding(&ctx.admin); // must panic — target met
}

// ─────────────────────────────────────────────────────────────────────────────
// Test: cancel_funding transitions to Cancelled state
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_cancel_funding_sets_cancelled_state() {
    let deadline = 1_000u64;
    let ctx = deploy(deadline);
    let vault = ctx.vault();

    // Deposit some (but not enough to meet target).
    ctx.asset().mint(&ctx.user, &10_000_000i128);
    vault.deposit(&ctx.user, &10_000_000i128, &ctx.user);

    ctx.env.ledger().with_mut(|li| li.timestamp = deadline + 1);
    vault.cancel_funding(&ctx.admin);

    assert_eq!(vault.vault_state(), VaultState::Cancelled);
}

// ─────────────────────────────────────────────────────────────────────────────
// Test: full cancel-refund flow — two users each get their deposit back
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_full_cancel_and_refund_flow() {
    let deadline = 1_000u64;
    let ctx = deploy(deadline);
    let vault = ctx.vault();

    let user2 = Address::generate(&ctx.env);

    // Each user deposits 10 USDC (total = 20 USDC < 100 USDC target).
    ctx.asset().mint(&ctx.user, &10_000_000i128);
    ctx.asset().mint(&user2, &10_000_000i128);
    vault.deposit(&ctx.user, &10_000_000i128, &ctx.user);
    vault.deposit(&user2, &10_000_000i128, &user2);

    ctx.env.ledger().with_mut(|li| li.timestamp = deadline + 1);
    vault.cancel_funding(&ctx.admin);
    assert_eq!(vault.vault_state(), VaultState::Cancelled);

    // User 1 refunds.
    let bal_before = ctx.asset().balance(&ctx.user);
    let returned = vault.refund(&ctx.user);
    let bal_after = ctx.asset().balance(&ctx.user);
    assert_eq!(returned, 10_000_000i128);
    assert_eq!(bal_after - bal_before, 10_000_000i128);
    assert_eq!(vault.balance(&ctx.user), 0);

    // User 2 refunds.
    let bal2_before = ctx.asset().balance(&user2);
    let returned2 = vault.refund(&user2);
    let bal2_after = ctx.asset().balance(&user2);
    assert_eq!(returned2, 10_000_000i128);
    assert_eq!(bal2_after - bal2_before, 10_000_000i128);
    assert_eq!(vault.balance(&user2), 0);
}

// ─────────────────────────────────────────────────────────────────────────────
// Test: refund fails when vault is not Cancelled  (Error #5 = InvalidVaultState)
// ─────────────────────────────────────────────────────────────────────────────

#[test]
#[should_panic]
fn test_refund_fails_when_vault_not_cancelled() {
    let ctx = deploy(9_999_999_999u64);
    ctx.asset().mint(&ctx.user, &10_000_000i128);
    ctx.vault().deposit(&ctx.user, &10_000_000i128, &ctx.user);
    ctx.vault().refund(&ctx.user); // must panic — not Cancelled
}

// ─────────────────────────────────────────────────────────────────────────────
// Test: refund fails when caller has no shares  (Error #18 = NoSharesToRefund)
// ─────────────────────────────────────────────────────────────────────────────

#[test]
#[should_panic]
fn test_refund_fails_when_no_shares() {
    let deadline = 1_000u64;
    let ctx = deploy(deadline);
    let vault = ctx.vault();

    ctx.asset().mint(&ctx.user, &10_000_000i128);
    vault.deposit(&ctx.user, &10_000_000i128, &ctx.user);

    ctx.env.ledger().with_mut(|li| li.timestamp = deadline + 1);
    vault.cancel_funding(&ctx.admin);

    let stranger = Address::generate(&ctx.env);
    vault.refund(&stranger); // must panic — no shares
}

// ─────────────────────────────────────────────────────────────────────────────
// Test: cannot double-refund  (Error #18 = NoSharesToRefund on second call)
// ─────────────────────────────────────────────────────────────────────────────

#[test]
#[should_panic]
fn test_cannot_double_refund() {
    let deadline = 1_000u64;
    let ctx = deploy(deadline);
    let vault = ctx.vault();

    ctx.asset().mint(&ctx.user, &10_000_000i128);
    vault.deposit(&ctx.user, &10_000_000i128, &ctx.user);

    ctx.env.ledger().with_mut(|li| li.timestamp = deadline + 1);
    vault.cancel_funding(&ctx.admin);

    vault.refund(&ctx.user); // first — ok
    vault.refund(&ctx.user); // second — must panic
}

// ─────────────────────────────────────────────────────────────────────────────
// Test: only operator can cancel_funding  (Error #3 = NotOperator)
// ─────────────────────────────────────────────────────────────────────────────

#[test]
#[should_panic]
fn test_cancel_funding_requires_operator() {
    let deadline = 1_000u64;
    let ctx = deploy(deadline);
    let vault = ctx.vault();

    ctx.asset().mint(&ctx.user, &10_000_000i128);
    vault.deposit(&ctx.user, &10_000_000i128, &ctx.user);

    ctx.env.ledger().with_mut(|li| li.timestamp = deadline + 1);
    vault.cancel_funding(&ctx.user); // non-operator — must panic
}

// ─────────────────────────────────────────────────────────────────────────────
// #1522 cancel_funding: authorization, state guard, `funding_cancelled` event
// ─────────────────────────────────────────────────────────────────────────────

fn contract_error(code: u32) -> soroban_sdk::Error {
    soroban_sdk::Error::from_contract_error(code)
}

/// Deposit below target and move past the deadline so cancel_funding is allowed.
fn ready_to_cancel(deadline: u64) -> Ctx {
    let ctx = deploy(deadline);
    ctx.asset().mint(&ctx.user, &10_000_000i128);
    ctx.vault().deposit(&ctx.user, &10_000_000i128, &ctx.user);
    ctx.env.ledger().with_mut(|li| li.timestamp = deadline + 1);
    ctx
}

#[test]
fn test_cancel_funding_rejects_unauthorized_callers() {
    let ctx = ready_to_cancel(1_000);
    let vault = ctx.vault();
    let stranger = Address::generate(&ctx.env);

    // Neither a depositor nor an unrelated address holds LifecycleManager.
    for caller in [ctx.user.clone(), stranger] {
        assert_eq!(
            vault.try_cancel_funding(&caller),
            Err(Ok(contract_error(3))), // NotOperator
        );
    }
    // Nothing changed: still Funding, so the admin can still cancel.
    assert_eq!(vault.vault_state(), VaultState::Funding);
    vault.cancel_funding(&ctx.admin);
    assert_eq!(vault.vault_state(), VaultState::Cancelled);
}

#[test]
fn test_cancel_funding_requires_caller_auth() {
    let ctx = ready_to_cancel(1_000);
    // Drop the blanket mock: the admin has not signed this call.
    ctx.env.set_auths(&[]);
    assert!(ctx.vault().try_cancel_funding(&ctx.admin).is_err());
    assert_eq!(ctx.vault().vault_state(), VaultState::Funding);
}

#[test]
fn test_cancel_funding_rejected_outside_funding_state() {
    let ctx = ready_to_cancel(1_000);
    let vault = ctx.vault();

    // Cancelled: a second cancel is rejected with InvalidVaultState (#5).
    vault.cancel_funding(&ctx.admin);
    assert_eq!(vault.try_cancel_funding(&ctx.admin), Err(Ok(contract_error(5))));
    assert_eq!(vault.vault_state(), VaultState::Cancelled);

    // Active: activate before the deadline, then try to cancel after it.
    let ctx2 = deploy(1_000);
    let vault2 = ctx2.vault();
    ctx2.asset().mint(&ctx2.user, &100_000_000i128);
    vault2.deposit(&ctx2.user, &100_000_000i128, &ctx2.user);
    vault2.activate_vault(&ctx2.admin);
    ctx2.env.ledger().with_mut(|li| li.timestamp = 1_001);
    assert_eq!(vault2.try_cancel_funding(&ctx2.admin), Err(Ok(contract_error(5))));
    assert_eq!(vault2.vault_state(), VaultState::Active);
}

#[test]
fn test_cancel_funding_emits_funding_cancelled_event() {
    use soroban_sdk::{symbol_short, testutils::Events as _, IntoVal, Val};

    let ctx = ready_to_cancel(1_000);
    ctx.vault().cancel_funding(&ctx.admin);

    let expected_topics: soroban_sdk::Vec<Val> = (symbol_short!("fund_cxl"),).into_val(&ctx.env);
    let matching: std::vec::Vec<_> = ctx
        .env
        .events()
        .all()
        .iter()
        .filter(|(contract, topics, _)| contract == &ctx.vault_id && topics == &expected_topics)
        .collect();
    assert_eq!(matching.len(), 1, "exactly one funding_cancelled event");
    let ts: u64 = soroban_sdk::FromVal::from_val(&ctx.env, &matching[0].2);
    assert_eq!(ts, 1_001, "event carries the cancellation timestamp");
}

// ─────────────────────────────────────────────────────────────────────────────
// #1523 refund twice after a cancelled funding round
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_second_refund_fails_and_transfers_nothing() {
    let ctx = ready_to_cancel(1_000);
    let vault = ctx.vault();

    vault.cancel_funding(&ctx.admin);
    assert_eq!(vault.refund(&ctx.user), 10_000_000i128);

    let user_bal = ctx.asset().balance(&ctx.user);
    let vault_bal = ctx.asset().balance(&ctx.vault_id);
    let supply = vault.total_supply();

    // Second call: NoSharesToRefund (#18), and no funds or shares move.
    assert_eq!(vault.try_refund(&ctx.user), Err(Ok(contract_error(18))));
    assert_eq!(ctx.asset().balance(&ctx.user), user_bal);
    assert_eq!(ctx.asset().balance(&ctx.vault_id), vault_bal);
    assert_eq!(vault.total_supply(), supply);
    assert_eq!(vault.balance(&ctx.user), 0);
}

#[test]
fn test_double_refund_does_not_block_other_depositors() {
    let deadline = 1_000u64;
    let ctx = deploy(deadline);
    let vault = ctx.vault();
    let user2 = Address::generate(&ctx.env);
    let user3 = Address::generate(&ctx.env);

    for (who, amount) in [(&ctx.user, 10_000_000i128), (&user2, 20_000_000), (&user3, 5_000_000)] {
        ctx.asset().mint(who, &amount);
        vault.deposit(who, &amount, who);
    }
    ctx.env.ledger().with_mut(|li| li.timestamp = deadline + 1);
    vault.cancel_funding(&ctx.admin);

    assert_eq!(vault.refund(&ctx.user), 10_000_000i128);
    assert_eq!(vault.try_refund(&ctx.user), Err(Ok(contract_error(18))));

    // The failed second refund left the others' funds intact.
    let before2 = ctx.asset().balance(&user2);
    assert_eq!(vault.refund(&user2), 20_000_000i128);
    assert_eq!(ctx.asset().balance(&user2) - before2, 20_000_000i128);

    let before3 = ctx.asset().balance(&user3);
    assert_eq!(vault.refund(&user3), 5_000_000i128);
    assert_eq!(ctx.asset().balance(&user3) - before3, 5_000_000i128);

    assert_eq!(vault.total_supply(), 0);
    assert_eq!(ctx.asset().balance(&ctx.vault_id), 0);
}

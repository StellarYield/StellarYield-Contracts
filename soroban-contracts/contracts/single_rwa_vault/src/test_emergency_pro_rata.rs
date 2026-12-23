//! Tests for pro-rata emergency claims with several holders (issue #1518).
//!
//! Covers `emergency_enable_pro_rata` followed by `emergency_claim` from
//! three or more holders with different balances.  Verifies:
//! - Each holder receives their exact pro-rata share.
//! - `pending_emergency_claim` reaches 0 after each claim.
//! - The vault balance is fully distributed (apart from rounding dust
//!   that arises from integer division when supply does not divide evenly).

#![allow(unused_imports)]

extern crate std;

use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, Env,
};

use crate::tests::{fund_user, make_vault, MockTokenClient};
use crate::SingleRWAVaultClient;

// ─────────────────────────────────────────────────────────────────────────────
// Helper: transition the vault to Active state.
// ─────────────────────────────────────────────────────────────────────────────

/// Transition the vault to Active state so that emergency_enable_pro_rata can run.
fn activate_vault(env: &Env, vault_id: &Address, admin: &Address) {
    SingleRWAVaultClient::new(env, vault_id).activate_vault(admin);
}

// ─────────────────────────────────────────────────────────────────────────────
// Three holders — equal deposits
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_pro_rata_three_equal_holders() {
    let e = Env::default();
    e.mock_all_auths();

    let (vault_id, token_id, zkme_id, admin) = make_vault(&e);
    let vault = SingleRWAVaultClient::new(&e, &vault_id);
    let token = MockTokenClient::new(&e, &token_id);

    let alice = Address::generate(&e);
    let bob = Address::generate(&e);
    let carol = Address::generate(&e);

    // Each deposits the same amount → equal share balances.
    let deposit = 3_000_000i128; // 3 USDC (6 dec)
    fund_user(&e, &vault_id, &token_id, &zkme_id, &alice, deposit);
    fund_user(&e, &vault_id, &token_id, &zkme_id, &bob, deposit);
    fund_user(&e, &vault_id, &token_id, &zkme_id, &carol, deposit);

    activate_vault(&e, &vault_id, &admin);

    // Mint extra tokens into the vault to simulate yield accumulation.
    let extra = 3_000_000i128;
    token.mint(&vault_id, &extra);

    let vault_balance_before = token.balance(&vault_id);
    let total_supply = vault.total_supply();

    vault.emergency_enable_pro_rata(&admin);

    // Verify pending amounts equal 1/3 of the total balance each.
    let alice_shares = vault.balance(&alice);
    let bob_shares = vault.balance(&bob);
    let carol_shares = vault.balance(&carol);

    let expected_alice = (vault_balance_before * alice_shares) / total_supply;
    let expected_bob = (vault_balance_before * bob_shares) / total_supply;
    let expected_carol = (vault_balance_before * carol_shares) / total_supply;

    assert_eq!(vault.pending_emergency_claim(&alice), expected_alice);
    assert_eq!(vault.pending_emergency_claim(&bob), expected_bob);
    assert_eq!(vault.pending_emergency_claim(&carol), expected_carol);

    // Alice claims.
    let alice_claimed = vault.emergency_claim(&alice);
    assert_eq!(alice_claimed, expected_alice);
    assert_eq!(token.balance(&alice), expected_alice);
    // pending drops to 0 after the claim.
    assert_eq!(vault.pending_emergency_claim(&alice), 0);

    // Bob claims.
    let bob_claimed = vault.emergency_claim(&bob);
    assert_eq!(bob_claimed, expected_bob);
    assert_eq!(token.balance(&bob), expected_bob);
    assert_eq!(vault.pending_emergency_claim(&bob), 0);

    // Carol claims.
    let carol_claimed = vault.emergency_claim(&carol);
    assert_eq!(carol_claimed, expected_carol);
    assert_eq!(token.balance(&carol), expected_carol);
    assert_eq!(vault.pending_emergency_claim(&carol), 0);

    // Vault balance should be zero or only contain rounding dust (< number of holders).
    let dust = token.balance(&vault_id);
    assert!(dust < 3, "unexpected vault remainder: {}", dust);
}

// ─────────────────────────────────────────────────────────────────────────────
// Three holders — different balances
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_pro_rata_three_different_balances() {
    let e = Env::default();
    e.mock_all_auths();

    let (vault_id, token_id, zkme_id, admin) = make_vault(&e);
    let vault = SingleRWAVaultClient::new(&e, &vault_id);
    let token = MockTokenClient::new(&e, &token_id);

    let alice = Address::generate(&e);
    let bob = Address::generate(&e);
    let carol = Address::generate(&e);

    // Different deposit sizes → different share balances.
    fund_user(&e, &vault_id, &token_id, &zkme_id, &alice, 1_000_000); // 1 USDC
    fund_user(&e, &vault_id, &token_id, &zkme_id, &bob, 3_000_000);   // 3 USDC
    fund_user(&e, &vault_id, &token_id, &zkme_id, &carol, 6_000_000); // 6 USDC

    activate_vault(&e, &vault_id, &admin);

    let vault_balance_before = token.balance(&vault_id);
    let total_supply = vault.total_supply();

    vault.emergency_enable_pro_rata(&admin);

    let alice_shares = vault.balance(&alice);
    let bob_shares = vault.balance(&bob);
    let carol_shares = vault.balance(&carol);

    let expected_alice = (vault_balance_before * alice_shares) / total_supply;
    let expected_bob = (vault_balance_before * bob_shares) / total_supply;
    let expected_carol = (vault_balance_before * carol_shares) / total_supply;

    // Check pending view before any claim.
    assert_eq!(vault.pending_emergency_claim(&alice), expected_alice);
    assert_eq!(vault.pending_emergency_claim(&bob), expected_bob);
    assert_eq!(vault.pending_emergency_claim(&carol), expected_carol);

    // All three claim.
    assert_eq!(vault.emergency_claim(&alice), expected_alice);
    assert_eq!(vault.pending_emergency_claim(&alice), 0);

    assert_eq!(vault.emergency_claim(&bob), expected_bob);
    assert_eq!(vault.pending_emergency_claim(&bob), 0);

    assert_eq!(vault.emergency_claim(&carol), expected_carol);
    assert_eq!(vault.pending_emergency_claim(&carol), 0);

    // Dust tolerance: at most one lost unit per holder due to integer division.
    let dust = token.balance(&vault_id);
    assert!(dust < 3, "unexpected vault remainder: {}", dust);
}

// ─────────────────────────────────────────────────────────────────────────────
// Five holders — various balances
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_pro_rata_five_holders_various_balances() {
    let e = Env::default();
    e.mock_all_auths();

    let (vault_id, token_id, zkme_id, admin) = make_vault(&e);
    let vault = SingleRWAVaultClient::new(&e, &vault_id);
    let token = MockTokenClient::new(&e, &token_id);

    let deposits = [
        1_000_000i128,
        2_500_000i128,
        4_000_000i128,
        500_000i128,
        2_000_000i128,
    ];
    let mut holders: soroban_sdk::Vec<Address> = soroban_sdk::Vec::new(&e);
    for &dep in deposits.iter() {
        let user = Address::generate(&e);
        fund_user(&e, &vault_id, &token_id, &zkme_id, &user, dep);
        holders.push_back(user);
    }

    activate_vault(&e, &vault_id, &admin);

    let vault_balance_before = token.balance(&vault_id);
    let total_supply = vault.total_supply();

    vault.emergency_enable_pro_rata(&admin);

    // Collect expected amounts and verify pending view.
    let mut expected: soroban_sdk::Vec<i128> = soroban_sdk::Vec::new(&e);
    for i in 0..holders.len() {
        let user = holders.get_unchecked(i);
        let user_shares = vault.balance(&user);
        let exp = (vault_balance_before * user_shares) / total_supply;
        assert_eq!(vault.pending_emergency_claim(&user), exp);
        expected.push_back(exp);
    }

    // Each holder claims and pending drops to 0.
    for i in 0..holders.len() {
        let user = holders.get_unchecked(i);
        let exp = expected.get_unchecked(i);
        assert_eq!(vault.emergency_claim(&user), exp);
        assert_eq!(vault.pending_emergency_claim(&user), 0);
    }

    // Rounding dust must be bounded by the number of holders.
    let dust = token.balance(&vault_id);
    assert!(
        dust < holders.len() as i128,
        "vault dust {} exceeds holder count",
        dust
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// pending_emergency_claim returns 0 outside of Emergency state
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_pending_emergency_claim_zero_when_not_emergency() {
    let e = Env::default();
    e.mock_all_auths();

    let (vault_id, token_id, zkme_id, _admin) = make_vault(&e);
    let vault = SingleRWAVaultClient::new(&e, &vault_id);

    let alice = Address::generate(&e);
    fund_user(&e, &vault_id, &token_id, &zkme_id, &alice, 5_000_000);

    // Vault is in Funding state — not Emergency.
    assert_eq!(vault.pending_emergency_claim(&alice), 0);
}

// ─────────────────────────────────────────────────────────────────────────────
// Double-claim is rejected
// ─────────────────────────────────────────────────────────────────────────────

#[test]
#[should_panic(expected = "Error(Contract, #30)")] // AlreadyClaimedEmergency
fn test_double_emergency_claim_panics() {
    let e = Env::default();
    e.mock_all_auths();

    let (vault_id, token_id, zkme_id, admin) = make_vault(&e);
    let vault = SingleRWAVaultClient::new(&e, &vault_id);

    let alice = Address::generate(&e);
    fund_user(&e, &vault_id, &token_id, &zkme_id, &alice, 5_000_000);

    activate_vault(&e, &vault_id, &admin);
    vault.emergency_enable_pro_rata(&admin);

    vault.emergency_claim(&alice);
    // Second claim must panic.
    vault.emergency_claim(&alice);
}

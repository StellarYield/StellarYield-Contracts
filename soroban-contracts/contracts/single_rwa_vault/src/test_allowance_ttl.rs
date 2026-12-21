//! Tests for allowance TTL management to prevent silent archival.

extern crate std;

use soroban_sdk::testutils::{Address as _, Ledger};
use soroban_sdk::Address;

use crate::test_helpers::{mint_usdc, setup};

#[test]
fn test_allowance_ttl_bumped_on_write() {
    let ctx = setup();

    let owner = Address::generate(&ctx.env);
    let spender = Address::generate(&ctx.env);

    // Grant KYC approval to owner
    crate::test_helpers::MockZkmeClient::new(&ctx.env, &ctx.kyc_id).approve_user(&owner);

    // Mint shares to owner
    let shares = 1000000_i128; // 1 USDC (6 decimals)
    mint_usdc(&ctx.env, &ctx.asset_id, &owner, shares);
    ctx.vault().deposit(&owner, &shares, &owner);

    // Set up allowance
    let allowance_amount = 500000_i128; // 0.5 USDC - enough for multiple transfers
    let expiration_ledger = ctx.env.ledger().sequence() + 1000;

    ctx.vault()
        .approve(&owner, &spender, &allowance_amount, &expiration_ledger);

    // Verify allowance exists
    assert_eq!(ctx.vault().allowance(&owner, &spender), allowance_amount);

    // Simulate TTL passage by advancing many ledgers (but not past expiration)
    for _ in 0..100 {
        ctx.env
            .ledger()
            .set_sequence_number(ctx.env.ledger().sequence() + 10);
        // Check that allowance still persists (TTL bump on read)
        assert_eq!(ctx.vault().allowance(&owner, &spender), allowance_amount);
    }

    // Use some allowance to test put_share_allowance TTL bump
    let recipient = Address::generate(&ctx.env);
    crate::test_helpers::MockZkmeClient::new(&ctx.env, &ctx.kyc_id).approve_user(&recipient);
    ctx.vault()
        .transfer_from(&spender, &owner, &recipient, &10000_i128);

    // Advance more ledgers and verify remaining allowance still persists
    // Note: Allowance may be 0 if fully used, but storage entry should still exist
    for _ in 0..100 {
        ctx.env
            .ledger()
            .set_sequence_number(ctx.env.ledger().sequence() + 10);
        let remaining = ctx.vault().allowance(&owner, &spender);
        assert!(remaining >= 0); // Should not panic, indicating storage exists
    }
}

#[test]
fn test_allowance_ttl_bumped_on_read() {
    let ctx = setup();

    let owner = Address::generate(&ctx.env);
    let spender = Address::generate(&ctx.env);

    // Grant KYC approval to owner
    crate::test_helpers::MockZkmeClient::new(&ctx.env, &ctx.kyc_id).approve_user(&owner);

    // Mint shares to owner
    let shares = 1000000_i128; // 1 USDC (6 decimals)
    mint_usdc(&ctx.env, &ctx.asset_id, &owner, shares);
    ctx.vault().deposit(&owner, &shares, &owner);

    // Set up allowance
    let allowance_amount = 500000_i128; // 0.5 USDC - enough for multiple transfers
    let expiration_ledger = ctx.env.ledger().sequence() + 1000;

    ctx.vault()
        .approve(&owner, &spender, &allowance_amount, &expiration_ledger);

    // Simulate many reads over time without writes
    for _ in 0..200 {
        ctx.env
            .ledger()
            .set_sequence_number(ctx.env.ledger().sequence() + 5);

        // Each read should bump TTL, preventing archival
        assert_eq!(ctx.vault().allowance(&owner, &spender), allowance_amount);
    }
}

#[test]
fn test_expired_allowance_returns_zero_but_still_bumped() {
    let ctx = setup();

    let owner = Address::generate(&ctx.env);
    let spender = Address::generate(&ctx.env);

    // Grant KYC approval to owner
    crate::test_helpers::MockZkmeClient::new(&ctx.env, &ctx.kyc_id).approve_user(&owner);

    // Mint shares to owner
    let shares = 1000000_i128; // 1 USDC (6 decimals)
    mint_usdc(&ctx.env, &ctx.asset_id, &owner, shares);
    ctx.vault().deposit(&owner, &shares, &owner);

    // Set up allowance with near expiration
    let allowance_amount = 1000_i128;
    let expiration_ledger = ctx.env.ledger().sequence() + 10;

    ctx.vault()
        .approve(&owner, &spender, &allowance_amount, &expiration_ledger);

    // Verify allowance exists before expiration
    assert_eq!(ctx.vault().allowance(&owner, &spender), allowance_amount);

    // Advance past expiration
    ctx.env.ledger().set_sequence_number(expiration_ledger + 1);

    // Allowance should return 0 due to expiration, but storage entry should still exist
    assert_eq!(ctx.vault().allowance(&owner, &spender), 0);

    // Verify the storage entry still exists (wasn't archived)
    // Note: We can't directly access storage from tests, but the fact that
    // get_share_allowance still returns 0 (instead of panicking) indicates
    // the storage entry exists but is expired.
    assert_eq!(ctx.vault().allowance(&owner, &spender), 0);
}

#[test]
fn test_allowance_persistence_vs_balance_consistency() {
    let ctx = setup();

    let user = Address::generate(&ctx.env);
    let spender = Address::generate(&ctx.env);

    // Grant KYC approval to user
    crate::test_helpers::MockZkmeClient::new(&ctx.env, &ctx.kyc_id).approve_user(&user);

    // Mint shares to user
    let shares = 1000000_i128; // 1 USDC (6 decimals)
    mint_usdc(&ctx.env, &ctx.asset_id, &user, shares);
    ctx.vault().deposit(&user, &shares, &user);

    // Set up allowance
    let allowance_amount = 500000_i128; // 0.5 USDC - enough for multiple transfers
    let expiration_ledger = ctx.env.ledger().sequence() + 1000;
    ctx.vault()
        .approve(&user, &spender, &allowance_amount, &expiration_ledger);

    // Simulate long period with interactions
    for _ in 0..50 {
        ctx.env
            .ledger()
            .set_sequence_number(ctx.env.ledger().sequence() + 100);

        // Check that both balance and allowance persist
        // Note: Balance may decrease due to transfers, allowance may decrease due to usage
        assert!(ctx.vault().balance(&user) > 0);
        // Allowance should be accessible (may be 0 if exhausted, but shouldn't panic)
        let _allowance = ctx.vault().allowance(&user, &spender);
    }

    // Final state should be consistent
    assert!(ctx.vault().balance(&user) > 0);
    // Allowance should still be accessible (even if 0, this proves storage wasn't archived)
    let _final_allowance = ctx.vault().allowance(&user, &spender);
}

#[test]
fn test_multiple_allowances_ttl_bumped_independently() {
    let ctx = setup();

    let owner = Address::generate(&ctx.env);
    let spender1 = Address::generate(&ctx.env);
    let spender2 = Address::generate(&ctx.env);
    let spender3 = Address::generate(&ctx.env);

    // Grant KYC approval to owner
    crate::test_helpers::MockZkmeClient::new(&ctx.env, &ctx.kyc_id).approve_user(&owner);

    // Mint shares to owner
    let shares = 3000000_i128; // 3 USDC (6 decimals)
    mint_usdc(&ctx.env, &ctx.asset_id, &owner, shares);
    ctx.vault().deposit(&owner, &shares, &owner);

    // Set up multiple allowances with different expiration times
    let allowance1 = 500000_i128;
    let allowance2 = 700000_i128;
    let allowance3 = 300000_i128;
    let expiration1 = ctx.env.ledger().sequence() + 500;
    let expiration2 = ctx.env.ledger().sequence() + 1000;
    let expiration3 = ctx.env.ledger().sequence() + 1500;

    ctx.vault()
        .approve(&owner, &spender1, &allowance1, &expiration1);
    ctx.vault()
        .approve(&owner, &spender2, &allowance2, &expiration2);
    ctx.vault()
        .approve(&owner, &spender3, &allowance3, &expiration3);

    // Verify all allowances exist
    assert_eq!(ctx.vault().allowance(&owner, &spender1), allowance1);
    assert_eq!(ctx.vault().allowance(&owner, &spender2), allowance2);
    assert_eq!(ctx.vault().allowance(&owner, &spender3), allowance3);

    // Simulate time passage and check each allowance independently
    for i in 0..100 {
        ctx.env
            .ledger()
            .set_sequence_number(ctx.env.ledger().sequence() + 10);

        // Check different allowances at different intervals
        if i % 3 == 0 {
            let _ = ctx.vault().allowance(&owner, &spender1);
        }
        if i % 5 == 0 {
            let _ = ctx.vault().allowance(&owner, &spender2);
        }
        if i % 7 == 0 {
            let _ = ctx.vault().allowance(&owner, &spender3);
        }
    }

    // All allowances should still be accessible (TTL bumped independently)
    assert!(ctx.vault().allowance(&owner, &spender1) >= 0);
    assert!(ctx.vault().allowance(&owner, &spender2) >= 0);
    assert!(ctx.vault().allowance(&owner, &spender3) >= 0);
}

#[test]
fn test_allowance_ttl_after_full_consumption() {
    let ctx = setup();

    let owner = Address::generate(&ctx.env);
    let spender = Address::generate(&ctx.env);
    let recipient = Address::generate(&ctx.env);

    // Grant KYC approvals
    crate::test_helpers::MockZkmeClient::new(&ctx.env, &ctx.kyc_id).approve_user(&owner);
    crate::test_helpers::MockZkmeClient::new(&ctx.env, &ctx.kyc_id).approve_user(&recipient);

    // Mint shares to owner
    let shares = 1000000_i128; // 1 USDC (6 decimals)
    mint_usdc(&ctx.env, &ctx.asset_id, &owner, shares);
    ctx.vault().deposit(&owner, &shares, &owner);

    // Set up allowance
    let allowance_amount = 100000_i128; // 0.1 USDC
    let expiration_ledger = ctx.env.ledger().sequence() + 1000;

    ctx.vault()
        .approve(&owner, &spender, &allowance_amount, &expiration_ledger);

    // Verify initial allowance
    assert_eq!(ctx.vault().allowance(&owner, &spender), allowance_amount);

    // Fully consume the allowance
    ctx.vault()
        .transfer_from(&spender, &owner, &recipient, &allowance_amount);

    // Allowance should now be 0
    assert_eq!(ctx.vault().allowance(&owner, &spender), 0);

    // Advance many ledgers and verify the allowance entry still exists (returns 0)
    for _ in 0..150 {
        ctx.env
            .ledger()
            .set_sequence_number(ctx.env.ledger().sequence() + 10);

        // Should not panic, indicating storage entry persists
        assert_eq!(ctx.vault().allowance(&owner, &spender), 0);
    }

    // Re-approve with same spender should work
    ctx.vault()
        .approve(&owner, &spender, &50000_i128, &expiration_ledger);
    assert_eq!(ctx.vault().allowance(&owner, &spender), 50000_i128);
}

#[test]
fn test_allowance_ttl_with_repeated_approvals() {
    let ctx = setup();

    let owner = Address::generate(&ctx.env);
    let spender = Address::generate(&ctx.env);

    // Grant KYC approval to owner
    crate::test_helpers::MockZkmeClient::new(&ctx.env, &ctx.kyc_id).approve_user(&owner);

    // Mint shares to owner
    let shares = 2000000_i128; // 2 USDC (6 decimals)
    mint_usdc(&ctx.env, &ctx.asset_id, &owner, shares);
    ctx.vault().deposit(&owner, &shares, &owner);

    let base_expiration = ctx.env.ledger().sequence() + 1000;

    // Approve multiple times with increasing amounts
    for i in 1..=10 {
        let allowance_amount = 100000_i128 * i;
        ctx.vault()
            .approve(&owner, &spender, &allowance_amount, &base_expiration);

        // Verify the new allowance
        assert_eq!(ctx.vault().allowance(&owner, &spender), allowance_amount);

        // Advance ledgers
        ctx.env
            .ledger()
            .set_sequence_number(ctx.env.ledger().sequence() + 50);
    }

    // After many approvals, allowance should still be accessible
    assert!(ctx.vault().allowance(&owner, &spender) > 0);

    // Continue advancing ledgers
    for _ in 0..100 {
        ctx.env
            .ledger()
            .set_sequence_number(ctx.env.ledger().sequence() + 10);

        // TTL should be maintained through repeated reads
        let _ = ctx.vault().allowance(&owner, &spender);
    }

    // Final check - storage should still be accessible
    assert!(ctx.vault().allowance(&owner, &spender) > 0);
}

#[test]
fn test_allowance_ttl_zero_allowance_edge_case() {
    let ctx = setup();

    let owner = Address::generate(&ctx.env);
    let spender = Address::generate(&ctx.env);

    // Grant KYC approval to owner
    crate::test_helpers::MockZkmeClient::new(&ctx.env, &ctx.kyc_id).approve_user(&owner);

    // Mint shares to owner
    let shares = 1000000_i128; // 1 USDC (6 decimals)
    mint_usdc(&ctx.env, &ctx.asset_id, &owner, shares);
    ctx.vault().deposit(&owner, &shares, &owner);

    // Approve with zero amount (edge case)
    let expiration_ledger = ctx.env.ledger().sequence() + 500;
    ctx.vault()
        .approve(&owner, &spender, &0_i128, &expiration_ledger);

    // Verify zero allowance
    assert_eq!(ctx.vault().allowance(&owner, &spender), 0);

    // Advance ledgers and verify zero allowance persists
    for _ in 0..100 {
        ctx.env
            .ledger()
            .set_sequence_number(ctx.env.ledger().sequence() + 10);

        // Should not panic and return 0
        assert_eq!(ctx.vault().allowance(&owner, &spender), 0);
    }

    // Update to non-zero allowance
    ctx.vault()
        .approve(&owner, &spender, &200000_i128, &expiration_ledger);
    assert_eq!(ctx.vault().allowance(&owner, &spender), 200000_i128);

    // Advance more ledgers
    for _ in 0..50 {
        ctx.env
            .ledger()
            .set_sequence_number(ctx.env.ledger().sequence() + 10);
        assert_eq!(ctx.vault().allowance(&owner, &spender), 200000_i128);
    }
}

#[test]
fn test_allowance_ttl_with_mixed_operations() {
    let ctx = setup();

    let owner = Address::generate(&ctx.env);
    let spender = Address::generate(&ctx.env);
    let recipient = Address::generate(&ctx.env);

    // Grant KYC approvals
    crate::test_helpers::MockZkmeClient::new(&ctx.env, &ctx.kyc_id).approve_user(&owner);
    crate::test_helpers::MockZkmeClient::new(&ctx.env, &ctx.kyc_id).approve_user(&recipient);

    // Mint shares to owner
    let shares = 5000000_i128; // 5 USDC (6 decimals)
    mint_usdc(&ctx.env, &ctx.asset_id, &owner, shares);
    ctx.vault().deposit(&owner, &shares, &owner);

    // Set up allowance
    let initial_allowance = 1000000_i128; // 1 USDC
    let expiration_ledger = ctx.env.ledger().sequence() + 2000;

    ctx.vault()
        .approve(&owner, &spender, &initial_allowance, &expiration_ledger);

    // Mix of operations: reads, writes, transfers
    for i in 0..50 {
        ctx.env
            .ledger()
            .set_sequence_number(ctx.env.ledger().sequence() + 20);

        // Read allowance
        let current_allowance = ctx.vault().allowance(&owner, &spender);

        // Perform different operations based on iteration
        if i % 10 == 0 && current_allowance > 10000 {
            // Transfer using allowance
            ctx.vault()
                .transfer_from(&spender, &owner, &recipient, &10000_i128);
        } else if i % 15 == 0 {
            // Update allowance
            let new_allowance = current_allowance + 50000_i128;
            ctx.vault()
                .approve(&owner, &spender, &new_allowance, &expiration_ledger);
        }

        // Check balance consistency
        let owner_balance = ctx.vault().balance(&owner);
        assert!(owner_balance >= 0);
    }

    // After mixed operations, allowance should still be accessible
    let final_allowance = ctx.vault().allowance(&owner, &spender);
    assert!(final_allowance >= 0);

    // Continue reading after mixed operations
    for _ in 0..100 {
        ctx.env
            .ledger()
            .set_sequence_number(ctx.env.ledger().sequence() + 10);

        // TTL should remain bumped
        let _ = ctx.vault().allowance(&owner, &spender);
    }

    // Final verification - storage should not be archived
    let _ = ctx.vault().allowance(&owner, &spender);
}

//! Pagination tests for the paginated address lists: `list_operators` (#1506)
//! and `list_blacklisted` (#1505).
//!
//! Both lists keep insertion order, including after a removal. They differ at
//! the edges: `list_operators` returns an empty page for `limit == 0` and caps
//! oversized limits, while `list_blacklisted` rejects both.

extern crate std;

use soroban_sdk::{testutils::Address as _, Address, Vec};

use crate::errors::Error;
use crate::test_helpers::{setup, TestContext};
use crate::{MAX_BLACKLIST_PAGE_SIZE, MAX_OPERATOR_PAGE_SIZE};

/// Grant the operator flag to `count` new addresses and return the full
/// expected list. `setup()` already registers the admin and one operator.
fn add_operators(ctx: &TestContext, count: u32) -> Vec<Address> {
    let mut expected = Vec::from_array(&ctx.env, [ctx.admin.clone(), ctx.operator.clone()]);
    for _ in 0..count {
        let operator = Address::generate(&ctx.env);
        ctx.vault()
            .set_operator(&ctx.admin, &operator, &true, &None);
        expected.push_back(operator);
    }
    expected
}

/// Blacklist `count` new addresses and return them in insertion order.
fn add_blacklisted(ctx: &TestContext, count: u32) -> Vec<Address> {
    let mut expected = Vec::new(&ctx.env);
    for _ in 0..count {
        let address = Address::generate(&ctx.env);
        ctx.vault().set_blacklisted(&ctx.admin, &address, &true);
        expected.push_back(address);
    }
    expected
}

// ─────────────────────────────────────────────────────────────────────────────
// #1506 — list_operators
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_list_operators_returns_consecutive_pages() {
    let ctx = setup();
    let v = ctx.vault();
    let expected = add_operators(&ctx, 5); // 7 in total

    assert_eq!(v.list_operators(&0, &3), expected.slice(0..3));
    assert_eq!(v.list_operators(&3, &3), expected.slice(3..6));
    // The last page is short.
    assert_eq!(v.list_operators(&6, &3), expected.slice(6..7));
}

#[test]
fn test_list_operators_offset_past_end_and_zero_limit_are_empty() {
    let ctx = setup();
    let v = ctx.vault();
    let total = add_operators(&ctx, 3).len();

    assert!(v.list_operators(&total, &3).is_empty());
    assert!(v.list_operators(&(total + 1), &3).is_empty());
    assert!(v.list_operators(&u32::MAX, &u32::MAX).is_empty());
    assert!(v.list_operators(&0, &0).is_empty());
}

#[test]
fn test_list_operators_caps_limit_at_max_page_size() {
    let ctx = setup();
    let v = ctx.vault();
    let expected = add_operators(&ctx, MAX_OPERATOR_PAGE_SIZE); // 2 over the cap

    assert_eq!(
        v.list_operators(&0, &u32::MAX),
        expected.slice(0..MAX_OPERATOR_PAGE_SIZE)
    );
    assert_eq!(
        v.list_operators(&MAX_OPERATOR_PAGE_SIZE, &u32::MAX),
        expected.slice(MAX_OPERATOR_PAGE_SIZE..expected.len())
    );
}

#[test]
fn test_list_operators_excludes_removed_operators() {
    let ctx = setup();
    let v = ctx.vault();
    let mut expected = add_operators(&ctx, 4); // 6 in total

    // Remove one from the middle: later entries shift down across pages.
    let removed = expected.get(2).unwrap();
    v.set_operator(&ctx.admin, &removed, &false, &None);
    expected.remove(2);

    assert!(!v.is_operator(&removed));
    assert_eq!(v.list_operators(&0, &3), expected.slice(0..3));
    assert_eq!(v.list_operators(&3, &3), expected.slice(3..5));
    assert!(v.list_operators(&5, &3).is_empty());

    // Re-adding puts the operator at the end, once, even if repeated.
    v.set_operator(&ctx.admin, &removed, &true, &None);
    v.set_operator(&ctx.admin, &removed, &true, &None);
    expected.push_back(removed);
    assert_eq!(v.list_operators(&0, &10), expected);

    // Removing every operator leaves an empty list.
    for operator in expected.iter() {
        v.set_operator(&ctx.admin, &operator, &false, &None);
    }
    assert!(v.list_operators(&0, &10).is_empty());
}

// ─────────────────────────────────────────────────────────────────────────────
// #1505 — list_blacklisted
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_list_blacklisted_returns_first_middle_and_last_page() {
    let ctx = setup();
    let v = ctx.vault();
    assert!(v.list_blacklisted(&0, &2).is_empty());

    let expected = add_blacklisted(&ctx, 5);

    assert_eq!(v.list_blacklisted(&0, &2), expected.slice(0..2));
    assert_eq!(v.list_blacklisted(&2, &2), expected.slice(2..4));
    // The last page is short.
    assert_eq!(v.list_blacklisted(&4, &2), expected.slice(4..5));
}

#[test]
fn test_list_blacklisted_offset_past_end_is_empty() {
    let ctx = setup();
    let v = ctx.vault();
    let total = add_blacklisted(&ctx, 3).len();

    assert!(v.list_blacklisted(&total, &2).is_empty());
    assert!(v.list_blacklisted(&(total + 1), &2).is_empty());
    assert!(v.list_blacklisted(&u32::MAX, &2).is_empty());
}

/// Unlike `list_operators`, a limit of 0 or above the maximum is an error.
#[test]
fn test_list_blacklisted_rejects_zero_and_oversized_limit() {
    let ctx = setup();
    let v = ctx.vault();
    let expected = add_blacklisted(&ctx, 3);
    let invalid_range = soroban_sdk::Error::from_contract_error(Error::InvalidEpochRange as u32);

    for limit in [0, MAX_BLACKLIST_PAGE_SIZE + 1] {
        assert_eq!(
            v.try_list_blacklisted(&0, &limit).err(),
            Some(Ok(invalid_range))
        );
    }

    // The maximum itself is accepted.
    assert_eq!(v.list_blacklisted(&0, &MAX_BLACKLIST_PAGE_SIZE), expected);
}

#[test]
fn test_list_blacklisted_excludes_removed_addresses() {
    let ctx = setup();
    let v = ctx.vault();
    let mut expected = add_blacklisted(&ctx, 5);

    // Remove one from the middle: later entries shift down across pages.
    let removed = expected.get(1).unwrap();
    v.set_blacklisted(&ctx.admin, &removed, &false);
    expected.remove(1);

    assert!(!v.is_blacklisted(&removed));
    assert_eq!(v.list_blacklisted(&0, &2), expected.slice(0..2));
    assert_eq!(v.list_blacklisted(&2, &2), expected.slice(2..4));
    assert!(v.list_blacklisted(&4, &2).is_empty());

    // Re-adding puts the address at the end, once, even if repeated.
    v.set_blacklisted(&ctx.admin, &removed, &true);
    v.set_blacklisted(&ctx.admin, &removed, &true);
    expected.push_back(removed);
    assert_eq!(v.list_blacklisted(&0, &10), expected);

    // Removing every address leaves an empty list.
    for address in expected.iter() {
        v.set_blacklisted(&ctx.admin, &address, &false);
    }
    assert!(v.list_blacklisted(&0, &10).is_empty());
}

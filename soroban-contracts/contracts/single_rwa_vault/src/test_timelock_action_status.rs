//! Tests for `get_timelock_action` status across the full action lifecycle (issue #1519).
//!
//! Verifies the returned `TimelockAction` struct at each lifecycle step:
//! - After `propose_action`: pending, not executed, not cancelled.
//! - After `cancel_action`: cancelled flag is set.
//! - After `execute_action`: executed flag is set (or the action panics for
//!   unimplemented action types — the flag state is verified up to that point).
//! - For an unknown ID: `get_timelock_action` returns `None`.

#![allow(unused_imports)]

extern crate std;

use soroban_sdk::{testutils::{Address as _, Ledger as _}, Address, Bytes, Env};

use crate::test_helpers::setup;
use crate::types::ActionType;
use crate::SingleRWAVaultClient;

// ─────────────────────────────────────────────────────────────────────────────
// After propose: action is pending, not executed, not cancelled
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_get_timelock_action_after_propose() {
    let ctx = setup();
    let admin = ctx.admin.clone();
    let data = Bytes::new(&ctx.env);

    let before = ctx.env.ledger().timestamp();
    let action_id = ctx.vault().propose_action(&admin, &ActionType::TransferAdmin, &data);
    let after = ctx.env.ledger().timestamp();

    let action = ctx
        .vault()
        .get_timelock_action(&action_id)
        .expect("action must exist after propose");

    assert_eq!(action.action_type, ActionType::TransferAdmin);
    assert!(!action.executed, "must not be executed yet");
    assert!(!action.cancelled, "must not be cancelled yet");
    // proposed_at is within the bracket of timestamps recorded before/after the call.
    assert!(
        action.proposed_at >= before && action.proposed_at <= after,
        "proposed_at out of range"
    );
    // executable_at must be exactly proposed_at + timelock delay (172800 s = 48 h).
    assert_eq!(action.executable_at, action.proposed_at + 172800);
}

// ─────────────────────────────────────────────────────────────────────────────
// After cancel: cancelled flag is set, executed flag remains false
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_get_timelock_action_after_cancel() {
    let ctx = setup();
    let admin = ctx.admin.clone();
    let data = Bytes::new(&ctx.env);

    let action_id = ctx.vault().propose_action(&admin, &ActionType::TransferAdmin, &data);

    ctx.vault().cancel_action(&admin, &action_id);

    let action = ctx
        .vault()
        .get_timelock_action(&action_id)
        .expect("action must exist after cancel");

    assert!(action.cancelled, "cancelled flag must be set");
    assert!(!action.executed, "executed flag must remain false");
}

// ─────────────────────────────────────────────────────────────────────────────
// After execute: execute_action panics (NotSupported) for all current action
// types, so we verify the action's state is still pending right before the
// attempt — confirming the flag would only flip on a successful execution path.
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_get_timelock_action_state_before_execute_attempt() {
    let ctx = setup();
    let admin = ctx.admin.clone();
    let data = Bytes::new(&ctx.env);

    let action_id = ctx.vault().propose_action(&admin, &ActionType::TransferAdmin, &data);

    // Advance past the timelock delay.
    ctx.env
        .ledger()
        .set_timestamp(ctx.env.ledger().timestamp() + 172800 + 1);

    // Confirm the action is still pending just before execution is attempted.
    let action_before = ctx
        .vault()
        .get_timelock_action(&action_id)
        .expect("action must exist");

    assert!(!action_before.executed, "must not be executed before attempt");
    assert!(!action_before.cancelled, "must not be cancelled");
}

#[test]
#[should_panic(expected = "Error(Contract, #25)")] // NotSupported
fn test_execute_action_panics_not_supported() {
    let ctx = setup();
    let admin = ctx.admin.clone();
    let data = Bytes::new(&ctx.env);

    let action_id = ctx.vault().propose_action(&admin, &ActionType::TransferAdmin, &data);

    ctx.env
        .ledger()
        .set_timestamp(ctx.env.ledger().timestamp() + 172800 + 1);

    // All ActionType variants currently panic with NotSupported.
    ctx.vault().execute_action(&admin, &action_id);
}

// ─────────────────────────────────────────────────────────────────────────────
// Unknown ID: get_timelock_action returns None
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_get_timelock_action_unknown_id_returns_none() {
    let ctx = setup();

    // No actions have been proposed; any ID should return None.
    let result = ctx.vault().get_timelock_action(&999u32);
    assert!(result.is_none(), "expected None for unknown action ID");
}

// ─────────────────────────────────────────────────────────────────────────────
// Cancelled action cannot be executed
// ─────────────────────────────────────────────────────────────────────────────

#[test]
#[should_panic(expected = "Error(Contract, #37)")] // TimelockActionCancelled
fn test_cancelled_action_cannot_be_executed() {
    let ctx = setup();
    let admin = ctx.admin.clone();
    let data = Bytes::new(&ctx.env);

    let action_id = ctx.vault().propose_action(&admin, &ActionType::TransferAdmin, &data);
    ctx.vault().cancel_action(&admin, &action_id);

    // Advance past the delay.
    ctx.env
        .ledger()
        .set_timestamp(ctx.env.ledger().timestamp() + 172800 + 1);

    // Should panic with TimelockActionCancelled before NotSupported is reached.
    ctx.vault().execute_action(&admin, &action_id);
}

// ─────────────────────────────────────────────────────────────────────────────
// Multiple actions: each has an independent ID and independent state
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_multiple_actions_independent_state() {
    let ctx = setup();
    let admin = ctx.admin.clone();
    let data = Bytes::new(&ctx.env);

    let id1 = ctx.vault().propose_action(&admin, &ActionType::TransferAdmin, &data);
    let id2 = ctx.vault().propose_action(&admin, &ActionType::Upgrade, &data);

    ctx.vault().cancel_action(&admin, &id1);

    let action1 = ctx
        .vault()
        .get_timelock_action(&id1)
        .expect("action 1 must exist");
    let action2 = ctx
        .vault()
        .get_timelock_action(&id2)
        .expect("action 2 must exist");

    assert!(action1.cancelled, "action 1 must be cancelled");
    assert!(!action2.cancelled, "action 2 must remain pending");
    assert!(!action2.executed, "action 2 must not be executed");
}

// ─────────────────────────────────────────────────────────────────────────────
// WasmHashUpdate and EmergencyWithdraw action types are stored and readable
// ─────────────────────────────────────────────────────────────────────────────

#[test]
fn test_all_action_types_can_be_proposed_and_read() {
    let ctx = setup();
    let admin = ctx.admin.clone();
    let data = Bytes::new(&ctx.env);

    let types = [
        ActionType::TransferAdmin,
        ActionType::Upgrade,
        ActionType::WasmHashUpdate,
        ActionType::EmergencyWithdraw,
    ];

    for action_type in types {
        let id = ctx
            .vault()
            .propose_action(&admin, &action_type, &data);
        let stored = ctx
            .vault()
            .get_timelock_action(&id)
            .expect("action must be stored");
        assert_eq!(stored.action_type, action_type);
        assert!(!stored.executed);
        assert!(!stored.cancelled);
    }
}

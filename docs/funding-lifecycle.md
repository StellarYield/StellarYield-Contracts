# Funding Lifecycle Guide

This guide describes the funding lifecycle of `single_rwa_vault`. A vault starts
in `Funding`, may move to `Active`, or may move to `Cancelled` after an unmet
funding deadline. `Cancelled` vaults expose a refund path.

## Funding target and deadline

The funding target and deadline are configured by the vault constructor.
`funding_target` is the asset amount required for activation. A target of `0`
is treated as already met. `funding_deadline` is a ledger timestamp; `0` means
no deadline is configured. The deadline can be queried with
`funding_deadline()`.

The lifecycle target can be changed after deployment with
`set_funding_target_with_reason(target, reason)` (or `set_funding_target(target)`
for an empty reason). The target reason is limited to 64 characters.

## Transitions

| Transition | Function | Required role | Conditions checked |
| --- | --- | --- | --- |
| Funding → Active | `activate_vault(operator)` | `LifecycleManager`; `FullOperator` and `Admin` also pass | Caller authenticates; vault is in `Funding`; if deadline is nonzero, ledger time must not exceed it; funding target must be met |
| Funding → Cancelled | `cancel_funding(caller)` | `LifecycleManager`; `FullOperator` and `Admin` also pass | Caller authenticates; vault is in `Funding`; deadline must be nonzero and already passed (`ledger timestamp > deadline`); target must still be unmet |
| Cancelled: depositor refund | `refund(caller)` | Depositor authenticates; no role assignment is required | Vault is `Cancelled`; withdraw/redeem freeze bit must be clear; caller must hold shares; reentrancy lock is acquired |

At the exact deadline timestamp, activation is still allowed (`timestamp >
deadline` is the passed check), but cancellation is not. After a deadline
passes, activation fails and cancellation becomes eligible only if the target
is unmet.

## Activation

1. A `LifecycleManager`, `FullOperator`, or `Admin` calls `activate_vault`.
2. The contract checks authentication and the role.
3. The vault must be in `Funding`.
4. If a deadline exists, the current ledger timestamp must be no later than the
   deadline.
5. `is_funding_target_met()` must be true.
6. The vault moves from `Funding` to `Active` and records the activation
   timestamp.

## Cancellation and refunds

Cancellation is available only after the configured deadline passes while the
funding target remains unmet:

1. A `LifecycleManager`, `FullOperator`, or `Admin` calls `cancel_funding`.
2. The contract verifies the caller role and `Funding` state.
3. It requires a nonzero deadline and a ledger timestamp greater than that
   deadline.
4. It requires that the funding target is still unmet.
5. The vault moves to `Cancelled`.

After cancellation, each depositor refunds independently:

1. The depositor calls `refund(caller)` and authenticates.
2. The contract requires `Cancelled` state and verifies the withdraw/redeem
   freeze bit is clear.
3. The caller must have shares. Because funding has not yielded, the funding
   phase share price is 1:1.
4. The contract burns the caller's shares and resets their deposited amount.
5. The corresponding underlying assets are transferred to the caller.
6. A reentrancy lock and burn-before-transfer checks prevent a second refund or
   reentrant double payout.

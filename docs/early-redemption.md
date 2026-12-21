# Early Redemption Guide

Early redemption lets a vault holder exit before maturity. The holder requests a
number of shares, the contract locks those shares in an escrow record, and a
lifecycle operator later approves the request. On approval the contract burns the
escrowed shares and pays the holder the underlying asset value snapshotted when
the request was created, minus the early-redemption fee.

This guide covers `single_rwa_vault`. It describes `request_early_redemption`,
`process_early_redemption`, `cancel_early_redemption`, and
`reject_early_redemption`, including the caller role, effects, fees, escrow, and
events for each step.

> Early redemption is different from `redeem`, which pays out immediately, and
> from `redeem_at_maturity`, which pays out when the vault matures. Both of those
> paths do not create a pending, operator-approved request.

## At a glance

| Step | Caller | Vault state | What happens to shares | What happens to assets | Fee |
| --- | --- | --- | --- | --- | --- |
| Request | Vault holder | `Active` | Move from holder balance to escrow | No vault asset movement | None |
| Process | `LifecycleManager` (or admin/full operator) | `Active` | Burn escrowed shares | Pay net assets to holder | Charged on gross assets |
| Cancel | Request owner | Any state, request must be pending | Return escrowed shares to holder balance | No vault asset movement | None |
| Reject | `LifecycleManager` (or admin/full operator) | Any state, request must be pending | Return escrowed shares to holder balance | No vault asset movement | None |

The vault's asset balance changes only when a request is processed. Cancel and
reject restore shares; they do not transfer underlying assets.

## Roles and preconditions

### Holder

The holder must pass the request prechecks and the request's own checks:

- The vault must be `Active`; a closed vault rejects the request with
  `InvalidVaultState` (5).
- The vault must not have the withdraw/redeem freeze flag set; a frozen vault
  rejects the request with `VaultPaused` (11).
- The holder must not be blacklisted; a blacklisted holder gets
  `AddressBlacklisted` (14).
- `shares` must be greater than zero; zero or negative amounts get `ZeroAmount`
  (13).
- The holder must have at least `shares` in its share balance, otherwise
  `InsufficientBalance` (20).
- The holder's deposit lock-up must have elapsed. If the vault has a lock-up
  period and the holder's deposit is too recent, the request fails with
  `VaultPaused` (11), reusing that error for compatibility.

The request also requires a Stellar signature from the caller
(`caller.require_auth()`), so the caller must sign with the key controlling the
holder address.

### Operator

`process_early_redemption` and `reject_early_redemption` require the
`LifecycleManager` role. The admin address and any holder of the `FullOperator`
role also pass the role check. A user with only `YieldOperator` cannot process
or reject an early redemption. A failed role check returns `NotOperator` (3).

`set_early_redemption_fee` also requires `LifecycleManager` (or admin/full
operator) and accepts a fee of 0 through 1000 basis points (0% through 10%).
A value above 1000 returns `FeeTooHigh` (22) and is not stored.

### Precheck helpers

`can_request_early_redemption(user, shares)` is a read-only advisory check. It
returns `Pass` or `Fail(reason)` for these reasons:

| Reason | Meaning |
| --- | --- |
| `NotActive` | Vault is not `Active`. |
| `Frozen` | The withdraw/redeem freeze flag is set. |
| `Blacklisted` | The user is blacklisted. |
| `ZeroAmount` | `shares` is zero or negative. |
| `InsufficientBalance` | The user does not hold enough shares. |
| `TooSmall` | The shares redeem to zero underlying assets at the current price. |

The precheck does not require a signature and does not check the deposit
lock-up. It is a convenience check; `request_early_redemption` still enforces
authentication and the lock-up.

`estimate_early_redemption_fee(shares)` is also read-only. It requires positive
shares and returns gross assets, fee, net assets, and the current fee rate. It
does not check the vault state, the caller's balance, or the lock-up.

## Step 1: Request an early redemption

CLI:

```bash
stellar contract invoke \
  --id <VAULT> \
  --source-account <USER_KEY> \
  --network testnet \
  -- request_early_redemption \
  --caller <HOLDER_ADDRESS> \
  --shares <SHARES>
```

`<SHARES>` is in the vault share token's smallest unit. The command returns the
new request ID.

Caller: the vault holder, authenticated by the provided key.

Effects, in order:

1. Verify the caller's signature, vault state, freeze flag, blacklist, positive
   amount, and lock-up.
2. Refresh the caller's share snapshot.
3. Check that the caller holds at least `shares`.
4. Snapshot `preview_redeem(shares)` as the locked asset value. This converts
   shares to underlying assets using the current share price and rounds down.
5. Move `shares` from the caller's balance into the caller's escrow balance.
6. Create a redemption request with:
   - `user`: the caller
   - `shares`: the requested shares
   - `request_time`: the current ledger timestamp
   - `processed`: false
   - `locked_asset_value`: the snapshot from step 4
   - `status`: `Pending`
7. Store the request under a new sequential ID (the counter is incremented) and
   emit the request event.

No underlying asset moves and the vault's asset balance does not change during
this step. The shares are escrowed in contract storage, not in a separate token
balance. The request ID starts at 1 and increases monotonically for the life of
the vault.

The request emits:

| Event | Topics | Data |
| --- | --- | --- |
| `erq_req` | `(erq_req, user)` | `(request_id, shares, queue_position)` |

`queue_position` is an approximate 1-based position in the pending queue at
submission time. It is computed with a best-effort scan and can be stale under
concurrent submissions, so treat it as a UI hint rather than a guarantee.

Possible failures include `VaultPaused` (11) for a frozen vault or an elapsed
lock-up violation, `InvalidVaultState` (5) when the vault is not active or is
closed, `AddressBlacklisted` (14), `ZeroAmount` (13), and `InsufficientBalance`
(20).

## Step 2: Process an early redemption

CLI:

```bash
stellar contract invoke \
  --id <VAULT> \
  --source-account <OPERATOR_KEY> \
  --network testnet \
  -- process_early_redemption \
  --operator <OPERATOR_ADDRESS> \
  --request_id <REQUEST_ID>
```

Caller: a lifecycle manager, admin, or full operator.

Effects, in order:

1. Verify the operator's signature and `LifecycleManager` role (admin and full
   operator also pass).
2. Require the vault to be `Active`.
3. Load the request and require its status to be `Pending`; otherwise the call
   fails with `AlreadyProcessed` (21). An unknown request ID fails with
   `InvalidRedemptionRequest` (24).
4. Require the caller's escrowed shares to cover the request; otherwise
   `InsufficientBalance` (20).
5. Read the asset value locked at request time and the current early-redemption
   fee rate. Compute:
   - `gross_assets = locked_asset_value`
   - `fee = gross_assets * fee_bps / 10_000` (integer division, floored for
     positive values)
   - `net_assets = gross_assets - fee`
6. Require the vault's current asset balance to cover `net_assets`; otherwise
   `InsufficientVaultBalance` (54). The operator can wait for more assets or
   ask the holder to cancel/reject.
7. Effects before the external asset transfer:
   - Mark the request `Approved` and processed.
   - Remove `shares` from the caller's escrow.
   - Reduce total share supply by `shares`.
   - Reduce total and per-user deposited accounting by `net_assets` (floored at
     zero for the user entry).
   - Record redemption activity for the current epoch.
8. Transfer `net_assets` from the vault to the holder. The fee remains in the
   vault and is available to other depositors.
9. Emit the processed event and release the reentrancy lock.

The holder receives `net_assets`, not the gross amount. The fee is charged only
when a request is processed; cancel and reject never charge it.

The processed event is:

| Event | Topics | Data |
| --- | --- | --- |
| `erq_done` | `(erq_done, user)` | `(request_id, net_assets)` |

The fee rate is read when the request is processed, so changing the fee after a
request is created changes the fee charged for that existing request. Only the
gross asset value is locked at request time.

Possible failures include `NotOperator` (3) for an unauthorized caller,
`InvalidVaultState` (5) when the vault is not active, `AlreadyProcessed` (21)
for a non-pending request, `InvalidRedemptionRequest` (24) for an unknown ID,
`InsufficientBalance` (20) when escrow is short, and
`InsufficientVaultBalance` (54) when the vault cannot cover the net payout.

## Step 3: Cancel an early redemption

CLI:

```bash
stellar contract invoke \
  --id <VAULT> \
  --source-account <USER_KEY> \
  --network testnet \
  -- cancel_early_redemption \
  --caller <HOLDER_ADDRESS> \
  --request_id <REQUEST_ID>
```

Caller: the holder who created the request.

Effects:

1. Verify the caller's signature.
2. Require the request to belong to the caller; otherwise `NotOperator` (3).
3. Require the request to be `Pending`; otherwise `AlreadyProcessed` (21).
4. Mark the request processed and set its status to `Rejected` so it cannot be
   processed later.
5. Move the requested shares from escrow back to the caller's share balance.
6. Emit the enriched cancellation event and the legacy cancellation event.

Cancel does not move underlying assets and does not charge a fee. It does not
require the vault to be active or not frozen; it only requires a pending request
owned by the caller. This lets a holder clean up a pending request if the vault
changes state or processing is delayed.

Events:

| Event | Topics | Data |
| --- | --- | --- |
| `erq_can2` | `(erq_can2, user)` | `(request_id, shares, UserCancelled)` |
| `erq_can` | `(erq_can, user)` | `(request_id, shares)` |

The enriched `erq_can2` event is emitted first so listeners that read the last
event still see the legacy `erq_can` layout. The custom reason field in the
v2 cancel event is empty.

## Step 4: Reject an early redemption

CLI:

```bash
stellar contract invoke \
  --id <VAULT> \
  --source-account <OPERATOR_KEY> \
  --network testnet \
  -- reject_early_redemption \
  --operator <OPERATOR_ADDRESS> \
  --request_id <REQUEST_ID> \
  --reason "<REASON>"
```

Caller: a lifecycle manager, admin, or full operator.

Effects:

1. Verify the operator's signature and `LifecycleManager` role (admin and full
   operator also pass).
2. Require the request to be `Pending`; otherwise `AlreadyProcessed` (21). An
   unknown request ID fails with `InvalidRedemptionRequest` (24).
3. Mark the request processed and set its status to `Rejected`.
4. Move the requested shares from the user's escrow back to the user's share
   balance.
5. Emit the enriched rejection event with the operator-supplied reason and the
   legacy cancellation event.

Reject does not move underlying assets and does not charge a fee. It does not
require the vault to be active or not frozen; it only requires a pending request.

Events:

| Event | Topics | Data |
| --- | --- | --- |
| `erq_rej2` | `(erq_rej2, user)` | `(request_id, shares, OperatorRejected, reason)` |
| `erq_can` | `(erq_can, user)` | `(request_id, shares)` |

The custom `reason` is emitted in the enriched v2 event. It is not stored on the
redemption request record, so it cannot be queried later through the request
view; indexers should capture it from the event.

The fee-update event is:

| Event | Topics | Data |
| --- | --- | --- |
| `fee_set` | `(fee_set,)` | `(fee_bps)` |

## Fees and escrow in detail

### Fee formula

For a request with locked gross assets `G` and a current fee rate of `F` basis
points:

```text
fee = (G * F) / 10_000
net = G - fee
```

All values are in the underlying asset's smallest unit. The division is integer
division, so for positive values the fee is floored. `estimate_early_redemption_fee`
returns the same numbers without changing state:

| Field | Meaning |
| --- | --- |
| `gross_assets` | Assets `shares` would redeem for before the fee. |
| `fee_amount` | `gross_assets * fee_bps / 10_000`. |
| `net_assets` | `gross_assets - fee_amount`, paid to the holder. |
| `fee_bps` | Current fee rate in basis points. |

The fee rate is capped at 1000 bps (10%) by `set_early_redemption_fee`. A fee of
0 is allowed. The fee is charged once, when the request is processed. Cancelling
or rejecting returns shares and does not deduct the fee.

### What escrow means

Escrow is share accounting inside the vault, not a separate escrow token:

- On request, `shares` move from the holder's transferable share balance to the
  holder's escrow balance.
- While pending, the holder cannot transfer or redeem those shares through the
  normal share balance because they are no longer in it.
- On process, the escrowed shares are burned and total supply falls.
- On cancel/reject, the escrowed shares are returned to the holder's balance.

The payout amount is not the escrowed share count at processing time. It is the
`locked_asset_value` snapshot taken at request time, converted to underlying
assets with the share price at that moment and reduced by the current fee. This
protects the holder from share-price moves caused by yield distributions or
other vault activity between request and processing. It does not protect against
the vault lacking liquidity at processing time; the `InsufficientVaultBalance`
(54) guard can still cause processing to fail.

## Worked example

Assume:

- The vault holds 1,000,000,000 assets and has 1,000,000,000 shares outstanding,
  so the share price is 1:1 for this example.
- The early-redemption fee is 200 bps (2%).
- An underlying asset has 7 decimals, so 250 units are `250000000` stroops.
- A holder requests `250000000` shares.

1. `estimate_early_redemption_fee` with `250000000` shares returns:

   | Field | Value |
   | --- | --- |
   | `gross_assets` | `250000000` |
   | `fee_amount` | `5000000` |
   | `net_assets` | `245000000` |
   | `fee_bps` | `200` |

   The calculation is `250000000 * 200 / 10000 = 5000000`, and
   `250000000 - 5000000 = 245000000`.

2. The holder calls `request_early_redemption` for `250000000` shares. Suppose
   this creates request ID `1` and the locked asset value is `250000000`.

   - Holder share balance decreases by `250000000`.
   - Holder escrow increases by `250000000`.
   - Vault asset balance is unchanged.
   - The `erq_req` event is emitted with request ID `1`, the shares, and the
     approximate queue position.

3. If the vault's asset balance is sufficient, an operator calls
   `process_early_redemption` for request `1`.

   - Holder receives `245000000` underlying units.
   - Escrow returns to 0.
   - Total supply decreases by `250000000`.
   - `5000000` units remain in the vault.
   - The `erq_done` event is emitted with request ID `1` and net assets
     `245000000`.

4. If the holder instead calls `cancel_early_redemption` for request `1`, the
   holder's share balance increases by `250000000`, escrow returns to 0, no
   assets move, and no fee is charged. The request is marked rejected and cannot
   be processed later.

If the vault's share price is not 1:1, replace `250000000` in the gross column
with the value returned by `preview_redeem` (or the `gross_assets` field from
`estimate_early_redemption_fee`). The fee is still `gross * fee_bps / 10000`.

## Failure reference

| Error | Code | Where it can appear |
| --- | --- | --- |
| `NotOperator` | 3 | Non-owner cancel, or process/reject/fee-set by an account without the required role. |
| `InvalidVaultState` | 5 | Request/process when the vault is not active, or any operation on a closed vault where the check applies. |
| `VaultPaused` | 11 | Request when the withdraw/redeem freeze is set or the deposit lock-up has not elapsed. |
| `ZeroAmount` | 13 | Request/estimate with non-positive shares. |
| `AddressBlacklisted` | 14 | Request by a blacklisted holder. |
| `InsufficientBalance` | 20 | Request for more shares than held, or process when escrow is short. |
| `AlreadyProcessed` | 21 | Double process/cancel/reject, or acting on a non-pending request. |
| `FeeTooHigh` | 22 | `set_early_redemption_fee` above 1000 bps. |
| `InvalidRedemptionRequest` | 24 | Process/reject with an unknown request ID. |
| `InsufficientVaultBalance` | 54 | Process when the vault cannot cover the net payout. |

Some checks reuse an error for compatibility: frozen vaults and lock-up violations
both surface as `VaultPaused` (11), and a non-owner cancel surfaces as
`NotOperator` (3).

## Operational notes

- Request IDs are sequential per vault and are never reused. Keep the ID returned
  by `request_early_redemption`; it is required for processing, cancellation,
  and rejection.
- A pending request can be processed only while the vault is `Active`. If the
  vault matures, is closed, or otherwise leaves `Active`, processing fails with
  `InvalidVaultState` (5); the holder can still cancel the request, and an
  operator can still reject it, because cancel/reject do not check vault state.
  Freezing the vault does not by itself block processing in the current
  implementation; processing only requires `Active` and a pending request.
- Processing does not re-run the original prechecks. It requires an active vault
  and a pending request, and it checks escrow and vault liquidity at that time.
- The queue position in `erq_req` is approximate. Use the request ID and the
  redemption request view for authoritative state.
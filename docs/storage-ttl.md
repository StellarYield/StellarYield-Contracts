# Contract Storage and TTL Policy

This guide describes the storage tiers used by `single_rwa_vault` and
`vault_factory`, when their TTLs are extended, and how to restore archived
entries.

Source of truth:
- Vault storage keys, TTL helpers, and data accessors:
  [`storage.rs`](../soroban-contracts/contracts/single_rwa_vault/src/storage.rs)
- Factory storage keys and TTL helpers:
  [`storage.rs`](../soroban-contracts/contracts/vault_factory/src/storage.rs)
- Entry-point calls to the vault instance TTL helper:
  [`lib.rs`](../soroban-contracts/contracts/single_rwa_vault/src/lib.rs)

## Storage tiers

| Contract and tier | Data stored |
| --- | --- |
| `single_rwa_vault` instance | Vault configuration and state, admin and role assignments, pause/freeze state, epoch counters and timestamps, timelock records, operator and address lists, emergency-distribution totals, lock-up configuration, investor counts, and per-epoch share-price snapshots. |
| `single_rwa_vault` persistent | Share balances and allowances; deposits, yield claims, and share snapshots; per-epoch yield and share totals; redemption requests and escrow balances; blacklist and transfer-exemption flags; emergency proposals and approvals; activity records; deposit timestamps; and yield shortfalls. |
| `vault_factory` instance | Admin and role assignments, version/configuration values, WASM hash, and deployment counter. |
| `vault_factory` persistent | Vault count and indexed registry entries, deploy-ID mappings, per-vault information, and vault lists grouped by asset. |
| Both contracts, temporary | None. Neither contract stores application data in temporary storage. |

Instance storage has one TTL for the contract instance; its keys do not receive
independent TTLs. Persistent storage has a separate TTL per entry.

## TTL constants

`extend_ttl(threshold, extend_to)` checks the entry's remaining TTL in ledgers.
When it is at or below `threshold`, the helper raises it to at least
`extend_to`; a call does not reset an entry that is already above the threshold.
The estimates below assume a five-second ledger close time.

| Storage | Threshold constant | Threshold | Extension constant | Extension target |
| --- | --- | ---: | --- | ---: |
| Vault instance | `INSTANCE_LIFETIME_THRESHOLD` | `518400` ledgers (~30 days) | `INSTANCE_BUMP_AMOUNT` | `535000` ledgers (~31 days) |
| Vault persistent entries | `BALANCE_LIFETIME_THRESHOLD` | `1036800` ledgers (~60 days) | `BALANCE_BUMP_AMOUNT` | `1069000` ledgers (~62 days) |
| Factory instance | `INSTANCE_LIFETIME_THRESHOLD` | `518400` ledgers (~30 days) | `INSTANCE_BUMP_AMOUNT` | `535000` ledgers (~31 days) |
| Factory persistent entries | `PERSIST_LIFETIME_THRESHOLD` | `1036800` ledgers (~60 days) | `PERSIST_BUMP_AMOUNT` | `1069000` ledgers (~62 days) |

## When TTLs are extended

### Vault instance

The constructor initially extends the instance TTL. The contract also calls
`bump_instance` from many state-changing entry points; this extends the
instance as a whole when its remaining TTL reaches the threshold above.
Read-only getters do not all bump the instance, so do not assume that any
arbitrary query refreshes its TTL.

### Vault persistent entries

The storage helpers use the vault persistent constants for writes and explicit
bumps. Share balances are bumped after mint, burn, and transfer operations, and
the public `balance` getter bumps an existing balance. Allowances are bumped
after writes and when an existing allowance is read. Other persistent records
are extended by their corresponding write helpers, including epoch yield/share
totals, user deposit and yield accounting, snapshots, redemption requests,
escrow, blacklist and transfer-exemption flags, emergency proposals and
approvals, activity records, deposit timestamps, and yield shortfalls.

Not every persistent record is refreshed on read. In particular,
`bump_user_data` is present but has no callers; user claim and snapshot records
are extended by their write helpers, not by that helper on every read.
`put_has_claimed_emergency` writes its marker but calls `bump_balance`, which
extends a balance entry rather than the emergency-claim marker. Check the
specific helper before relying on a read or write to keep an entry live.

### Factory persistent entries

`bump_persist` extends an existing persistent entry using the factory
`PERSIST_*` constants. It is called for registry counts and entries, deploy-ID
mappings, per-vault information, and per-asset vault lists when those values
are written or updated.

## Archival and restoration

When an entry's TTL expires, Soroban archives it; archival is not the same as
an application-level delete. An archived value is unavailable to normal
contract reads until it is restored. In this codebase, some getters return
defaults when a value is absent (for example, `0` for a balance or `false` for
a blacklist flag), so an archived entry must not be mistaken for its original
value.

Before retrying a call that needs archived data, submit a restoration
transaction with the Stellar CLI and an account that can pay the network fee.
To restore the contract instance, omit storage keys:

```sh
stellar contract restore \
  --contract-id <CONTRACT_ID> \
  --source-account <SOURCE_ACCOUNT> \
  --network testnet
```

To restore a persistent entry, provide its contract-data key as base64 XDR and
select persistent durability:

```sh
stellar contract restore \
  --contract-id <CONTRACT_ID> \
  --key-xdr <BASE64_KEY_XDR> \
  --durability persistent \
  --source-account <SOURCE_ACCOUNT> \
  --network testnet
```

Use the exact key for the archived entry; the CLI's `--key` option is for
symbol keys, while these contracts use typed storage keys. Restore each
required archived entry, then retry the original invocation. Restoration is
only possible while the archived entry remains available to the network.
Temporary entries would not be restorable, but these contracts do not use
temporary storage.

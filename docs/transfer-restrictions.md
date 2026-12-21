# Share Transfer Restrictions

This guide explains how the `single_rwa_vault` transfer checks combine for
`transfer` and `transfer_from`.

Source of truth:
- Transfer entry points and restriction helpers:
  [`lib.rs`](../soroban-contracts/contracts/single_rwa_vault/src/lib.rs)
- Storage defaults and restriction records:
  [`storage.rs`](../soroban-contracts/contracts/single_rwa_vault/src/storage.rs)
- Role inheritance and authorization:
  [`rbac-roles.md`](rbac-roles.md)

## Setters, getters, and roles

| Rule | Setter | Getter | Role needed to change it |
| --- | --- | --- | --- |
| Recipient KYC gate | `set_transfer_requires_kyc(caller, enabled)` | `transfer_requires_kyc()` | `ComplianceOfficer`; `Admin` and `FullOperator` also pass this role check |
| KYC verifier and cooperator | `set_zkme_verifier(caller, verifier)` and `set_cooperator(caller, cooperator)` | `zkme_verifier()` / `get_zkme_verifier()`, `cooperator()` / `get_cooperator()` | `ComplianceOfficer`; `Admin` and `FullOperator` also pass |
| Address blacklist | `set_blacklisted(caller, address, status)` | `is_blacklisted(address)` | `ComplianceOfficer`; `Admin` and `FullOperator` also pass |
| Transfer exemption | `set_transfer_exempt(caller, address, exempt)` | `is_transfer_exempt(address)` | `Admin` only |
| Lock-up period | `set_lock_up_period(admin, period)` | `lock_up_remaining(user)` | `Admin` only |
| User KYC status | Approval is maintained by the configured external verifier; the vault has no setter for an individual approval | `is_kyc_verified(user)` | `ComplianceOfficer` configures the verifier/cooperator; the external verifier controls approval. No role is needed to read status. |

The KYC status getter returns true when the verifier is set to the vault
contract itself (bypass mode), or when the configured verifier reports that
the configured cooperator approved the user. Otherwise it returns false.
The transfer-KYC gate defaults to enabled when its storage key is absent.

The lock-up period is global. The vault compares the user's most recent deposit
timestamp plus the current period with the current ledger timestamp.

## Evaluation order and precedence

1. `transfer` requires authorization from `from`. `transfer_from` requires
   authorization from `spender` and rejects a blacklisted spender.
2. Both entry points check the sender's lock-up before transfer exemptions.
   If a nonzero lock-up period has not elapsed since that sender's most recent
   deposit, the transfer is rejected (`VaultPaused` / shares locked).
3. The sender and recipient are checked against the blacklist. A blacklisted
   party is rejected even if the other party is exempt. `transfer_from` also
   rejects a blacklisted spender.
4. If either the sender or recipient is transfer-exempt, the transfer-KYC
   check is skipped.
5. Otherwise, when transfer KYC is enabled, the recipient must pass
   `is_kyc_verified`; an unverified recipient is rejected with
   `NotKYCVerified`. When transfer KYC is disabled, this check is skipped.

Thus, exemptions bypass only the transfer-KYC gate. They do not bypass the
sender lock-up, blacklist checks, or the authorization required by the token
entry point.

## Transfer outcome matrix

The table assumes the sender and recipient are not blacklisted and the sender's
lock-up has elapsed. Those two conditions are unconditional checks described
above.

| Either party is exempt | Transfer KYC enabled | Recipient KYC-verified | Transfer restriction result |
| --- | --- | --- | --- |
| Yes | Yes or no | Yes or no | Allowed by the transfer-KYC gate |
| No | No | Yes or no | Allowed by the transfer-KYC gate |
| No | Yes | Yes | Allowed by the transfer-KYC gate |
| No | Yes | No | Rejected: `NotKYCVerified` |

An allowed result in this table means these restrictions pass; the transfer
can still fail other token checks, such as insufficient balance or allowance.

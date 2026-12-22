# Freeze Flags Guide

`single_rwa_vault` uses three independent freeze bits. They are separate from
the vault pause state: freezing is a targeted operation, while pausing is a
vault-wide halt managed by `pause`/`unpause` and emergency procedures.

Freeze flags are read with `freeze_flags()`. Set them with
`set_freeze_flags(caller, flags)`; the caller must authenticate and have the
`TreasuryManager` role (the role check also permits `FullOperator` and `Admin`,
as documented in the RBAC implementation).

| Bit | Constant | Value | Operations blocked |
| --- | --- | ---: | --- |
| 0 | `FREEZE_DEPOSIT_MINT` | `1` | `deposit`, `mint` |
| 1 | `FREEZE_WITHDRAW_REDEEM` | `2` | `withdraw`, `redeem`, `redeem_at_maturity`, `refund`, `request_early_redemption` |
| 2 | `FREEZE_YIELD` | `4` | `distribute_yield`, `claim_yield`, `claim_yield_for_epoch` |

The flags are combined with bitwise OR. For example, `3` freezes deposits/mints
and withdrawals/redemptions, while `7` (`FREEZE_ALL`) freezes all three groups.
Unknown bits are not interpreted as named flags, so callers should use the
defined values rather than adding arbitrary mask bits.

## Freeze versus pause

Freezing one or more operations leaves the vault's other operation groups
available. A deposit freeze can be applied while yield claims and withdrawals
remain available, subject to their own checks. Pausing is broader:
`pause`/`unpause` and emergency flows control the vault-wide pause state and
related emergency behavior. The contract can also clear freeze flags as part of
specific pause/emergency operations; consult [Emergency Procedures](emergency-procedures.md)
for those flows.

## Setting a freeze

The following example freezes withdrawals and redemptions (`2`) and requires a
source account with the `TreasuryManager` role (or an account allowed by the
role hierarchy):

```bash
stellar contract invoke \
  --id <VAULT_CONTRACT_ID> \
  --source-account <TREASURY_MANAGER_KEY> \
  --network testnet \
  -- set_freeze_flags \
  --caller <TREASURY_MANAGER_ADDRESS> \
  --flags 2
```

To combine flags, pass their bitwise OR. For example, use `--flags 3` for
deposit/mint plus withdrawal/redeem freezing.

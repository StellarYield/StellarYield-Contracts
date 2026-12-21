#!/usr/bin/env bash
# =============================================================================
# distribute-yield.sh — Distribute yield to a vault from an operator key
#
# Usage:
#   ./scripts/distribute-yield.sh --vault <VAULT> --asset <ASSET> \
#     --operator <OPERATOR> --amount <STROOPS> [options]
#
# Steps:
#   1. Approve the vault to spend AMOUNT of the asset from OPERATOR.
#   2. Call distribute_yield(caller=OPERATOR, amount=AMOUNT) and print the new epoch.
#
# Environment variables (all required unless passed as flags):
#   VAULT_ADDRESS  Contract ID of the vault
#   ASSET          Contract ID of the underlying asset
#   OPERATOR       Stellar address authorized to distribute yield (and holder of the amount)
#   AMOUNT         Yield amount in the asset's smallest unit (stroops)
#   SOURCE_ACCOUNT Stellar CLI key name for OPERATOR (default: default)
#   NETWORK        Stellar network (default: testnet)
#   EXPIRY_LEDGER  Approval expiry ledger (default: latest ledger + ~30 days)
# =============================================================================

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck disable=SC1091
source "$SCRIPT_DIR/lib/common.sh"

VAULT_ADDRESS="${VAULT_ADDRESS:-}"
ASSET="${ASSET:-}"
OPERATOR="${OPERATOR:-}"
AMOUNT="${AMOUNT:-}"
SOURCE_ACCOUNT="${SOURCE_ACCOUNT:-default}"
NETWORK="${NETWORK:-testnet}"
EXPIRY_LEDGER="${EXPIRY_LEDGER:-}"

usage() {
    cat <<EOF
Usage:
  ./scripts/distribute-yield.sh --vault <VAULT> --asset <ASSET> \\
    --operator <OPERATOR> --amount <STROOPS> [options]

Approves the vault to spend AMOUNT of ASSET from OPERATOR, then calls
distribute_yield(caller=OPERATOR, amount=AMOUNT) and prints the new epoch.

Required:
  --vault <C...>          Vault contract ID
  --asset <C...>          Underlying asset contract ID
  --operator <G...>       Operator/stellar address that holds the yield and has the
                          YieldOperator role
  --amount <stroops>      Yield amount in the asset's smallest unit (must be > 0)

Options:
  --source-account <key>  Stellar CLI key name for OPERATOR (default: default)
  --network <network>     Stellar network (default: testnet)
  --expiry-ledger <n>     Approval expiry ledger (default: latest ledger + ~30 days)
  -h, --help              Show this message and exit.

Example:
  ./scripts/distribute-yield.sh \\
    --vault CAUZE223Z3225XAS6DTIAV3ZCK4SD3XSKURGALZJNSCW7CW5QYEHF557 \\
    --asset CBCOT7SKDAV5O7AOEBB2G7JTELFKSODKZNXZSVNJQD4HSFYYBHGX2YTE \\
    --operator GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF \\
    --amount 100000000 \\
    --source-account operator-key
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --vault)
            [[ $# -ge 2 ]] || die "--vault requires a value"
            VAULT_ADDRESS="$2"
            shift 2
            ;;
        --asset)
            [[ $# -ge 2 ]] || die "--asset requires a value"
            ASSET="$2"
            shift 2
            ;;
        --operator)
            [[ $# -ge 2 ]] || die "--operator requires a value"
            OPERATOR="$2"
            shift 2
            ;;
        --amount)
            [[ $# -ge 2 ]] || die "--amount requires a value"
            AMOUNT="$2"
            shift 2
            ;;
        --source-account)
            [[ $# -ge 2 ]] || die "--source-account requires a value"
            SOURCE_ACCOUNT="$2"
            shift 2
            ;;
        --network)
            [[ $# -ge 2 ]] || die "--network requires a value"
            NETWORK="$2"
            shift 2
            ;;
        --expiry-ledger)
            [[ $# -ge 2 ]] || die "--expiry-ledger requires a value"
            EXPIRY_LEDGER="$2"
            shift 2
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            die "Unknown option '$1'. Try --help."
            ;;
    esac
done

missing=""
[[ -n "$VAULT_ADDRESS" ]] || missing="$missing VAULT_ADDRESS/--vault"
[[ -n "$ASSET" ]] || missing="$missing ASSET/--asset"
[[ -n "$OPERATOR" ]] || missing="$missing OPERATOR/--operator"
[[ -n "$AMOUNT" ]] || missing="$missing AMOUNT/--amount"
if [[ -n "$missing" ]]; then
    die "Missing required argument(s):$missing. Try --help."
fi

validate_contract_id() {
    local var_name="$1"
    local value="${!var_name:-}"
    if [[ ! "$value" =~ ^C[A-Z2-7]{55}$ ]]; then
        die "Invalid $var_name '$value': must be a 56-character Stellar contract ID starting with C and containing only base32 characters (A-Z, 2-7)."
    fi
}

validate_address() {
    local var_name="$1"
    local value="${!var_name:-}"
    if [[ ! "$value" =~ ^G[A-Z2-7]{55}$ ]]; then
        die "Invalid $var_name '$value': must be a 56-character Stellar address starting with G and containing only base32 characters (A-Z, 2-7)."
    fi
}

validate_positive_i128() {
    local var_name="$1"
    local value="${!var_name:-}"
    local i128_max="170141183460469231731687303715884105727"

    if [[ ! "$value" =~ ^[0-9]+$ ]]; then
        die "Invalid $var_name '$value': must be a positive integer string in base units."
    fi
    if [[ "$value" == "0" ]]; then
        die "Invalid $var_name '$value': must be greater than zero."
    fi
    # Equal-length digit strings compare lexicographically, which matches numeric order.
# shellcheck disable=SC2071
if (( ${#value} > ${#i128_max} )) ||
   { (( ${#value} == ${#i128_max} )) && [[ "$value" > "$i128_max" ]]; }; then
        die "Invalid $var_name '$value': exceeds the i128 maximum."
    fi
}

validate_contract_id VAULT_ADDRESS
validate_contract_id ASSET
validate_address OPERATOR
validate_positive_i128 AMOUNT

command -v stellar >/dev/null 2>&1 || die "'stellar' CLI not found. Install with: cargo install --locked stellar-cli"

if [[ -z "$EXPIRY_LEDGER" ]]; then
    LATEST_LEDGER=$(stellar network status --network "$NETWORK" 2>/dev/null |
        grep -oE 'Latest Ledger Sequence: [0-9]+' |
        grep -oE '[0-9]+' |
        head -n1 || true)
    if [[ -z "$LATEST_LEDGER" ]]; then
        die "Could not determine the latest ledger; set EXPIRY_LEDGER explicitly."
    fi
    EXPIRY_LEDGER=$(( LATEST_LEDGER + 518400 ))
fi

if [[ ! "$EXPIRY_LEDGER" =~ ^[0-9]+$ ]]; then
    die "Invalid EXPIRY_LEDGER '$EXPIRY_LEDGER': must be a positive integer."
fi
if [[ "$EXPIRY_LEDGER" == "0" ]]; then
    die "Invalid EXPIRY_LEDGER '$EXPIRY_LEDGER': must be greater than zero."
fi

echo ""
info "Vault:            $VAULT_ADDRESS"
info "Asset:            $ASSET"
info "Operator:         $OPERATOR"
info "Source account:   $SOURCE_ACCOUNT"
info "Network:          $NETWORK"
info "Yield amount:     $AMOUNT stroops"
info "Expiry ledger:    $EXPIRY_LEDGER"
echo ""

info "Step 1/2 — Approving vault to spend $AMOUNT stroops of asset..."

stellar contract invoke \
    --id "$ASSET" \
    --source-account "$SOURCE_ACCOUNT" \
    --network "$NETWORK" \
    -- approve \
    --from "$OPERATOR" \
    --spender "$VAULT_ADDRESS" \
    --amount "$AMOUNT" \
    --expiration_ledger "$EXPIRY_LEDGER"

success "Approval granted."

info "Step 2/2 — Distributing $AMOUNT stroops of yield..."

EPOCH=$(stellar contract invoke \
    --id "$VAULT_ADDRESS" \
    --source-account "$SOURCE_ACCOUNT" \
    --network "$NETWORK" \
    -- distribute_yield \
    --caller "$OPERATOR" \
    --amount "$AMOUNT")

EPOCH=$(printf '%s' "$EPOCH" | tr -d '[:space:]')
if [[ ! "$EPOCH" =~ ^[0-9]+$ ]]; then
    die "distribute_yield did not return a numeric epoch. Output: $EPOCH"
fi

success "Yield distributed."
echo "  Vault:   $VAULT_ADDRESS"
echo "  Asset:   $ASSET"
echo "  Amount:  $AMOUNT stroops"
echo "  Epoch:   $EPOCH"
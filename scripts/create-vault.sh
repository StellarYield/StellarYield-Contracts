#!/usr/bin/env bash
# =============================================================================
# create-vault.sh — Create a SingleRWA vault through the deployed VaultFactory
#
# Usage:
#   ./scripts/create-vault.sh [--non-interactive]
#   ./scripts/create-vault.sh --help
#
# Environment variables (all prompted if not set):
#   FACTORY_ADDRESS  — contract ID of the deployed vault factory
#   SOURCE_ACCOUNT   — stellar-cli key name used to sign the transaction
#   OPERATOR_ADDRESS — Stellar address granted operator role on the new vault
#   ASSET            — contract ID of the deposit asset (defaults to DEFAULT_ASSET)
#   VAULT_NAME       — display name, e.g. "US Treasury 6-Month Bill"
#   VAULT_SYMBOL     — share token symbol, e.g. "syUSTB"
#   RWA_NAME         — underlying asset name, e.g. "US Treasury 6-Month Bill"
#   RWA_SYMBOL       — underlying asset symbol, e.g. "USTB6M"
#   RWA_DOCUMENT_URI — IPFS or HTTPS link to the RWA document
#   MATURITY_DATE    — Unix timestamp (seconds) for vault maturity
#   FUNDING_TARGET   — minimum deposit amount (in stroops) to activate the vault
#   MAX_DEPOSIT      — per-user deposit cap (in stroops); 0 = unlimited
#   EXIT_FEE_BPS     — early-redemption fee in basis points (e.g. 100 = 1%)
#   NETWORK          — stellar network (default: testnet)
#
# Pre-requisite:
#   Run deploy-testnet.sh first; this script sources .env.testnet automatically.
# =============================================================================

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CONTRACT_DIR="$SCRIPT_DIR/../soroban-contracts"
ENV_FILE="$CONTRACT_DIR/.env.testnet"

# shellcheck disable=SC1091
source "$SCRIPT_DIR/lib/common.sh"

NETWORK="${NETWORK:-testnet}"
NON_INTERACTIVE=false

usage() {
    cat <<EOF
Usage: ./scripts/create-vault.sh [--non-interactive]
       ./scripts/create-vault.sh --help

Creates a SingleRWA vault through the deployed VaultFactory.

Required environment variables (prompted if not set):
  FACTORY_ADDRESS   Contract ID of the deployed vault factory
  OPERATOR_ADDRESS  Stellar address granted the operator role
  VAULT_NAME        Vault display name
  VAULT_SYMBOL      Vault share token symbol
  RWA_NAME          Underlying asset name
  RWA_SYMBOL        Underlying asset symbol
  RWA_DOCUMENT_URI  IPFS or HTTPS link to the RWA document
  MATURITY_DATE     Unix timestamp (seconds) for vault maturity

Optional environment variables:
  NETWORK           Stellar network (default: testnet)
  SOURCE_ACCOUNT    Stellar CLI key name used to sign (default: default)
  ADMIN_ADDRESS     Stellar address used as the default operator
  DEFAULT_ASSET     Deposit asset contract ID used as the default ASSET
  ASSET             Deposit asset contract ID
  FUNDING_TARGET    Minimum deposit in stroops (default: 1000000000)
  MAX_DEPOSIT       Per-user deposit cap in stroops (default: 0)
  EXIT_FEE_BPS      Early-redemption fee in basis points (default: 100)
  RWA_CATEGORY      Underlying asset category (default: Government Debt)
  EXPECTED_APY_BPS  Expected APY in basis points (default: 0)
  MIN_DEPOSIT       Minimum deposit per user in stroops (default: 0)
  FUNDING_DEADLINE  Funding deadline Unix timestamp (default: 0)

Options:
  --non-interactive  Fail instead of prompting for missing variables.
  -h, --help         Show this message and exit.

Example:
  FACTORY_ADDRESS=C... OPERATOR_ADDRESS=G... MATURITY_DATE=1800000000 \\
    ./scripts/create-vault.sh --non-interactive
EOF
}

# NON_INTERACTIVE is read by prompt() in the sourced helper.
# shellcheck disable=SC2034
while [[ $# -gt 0 ]]; do
    case "$1" in
        -h|--help) usage; exit 0 ;;
        --non-interactive) NON_INTERACTIVE=true ;;
        *) die "Unknown option '$1'. Try --help." ;;
    esac
    shift
done

# ---------------------------------------------------------------------------
# Pre-flight
# ---------------------------------------------------------------------------

command -v stellar >/dev/null 2>&1 || die "'stellar' CLI not found. Install with: cargo install --locked stellar-cli"

# Load previously saved deployment environment
# shellcheck disable=SC1090
[[ -f "$ENV_FILE" ]] && source "$ENV_FILE" && info "Loaded config from $ENV_FILE"

# ---------------------------------------------------------------------------
# Gather parameters
# ---------------------------------------------------------------------------

echo ""
echo "=== Create StellarYield Vault ==="
echo ""

prompt FACTORY_ADDRESS  "VaultFactory contract ID"
prompt SOURCE_ACCOUNT   "Stellar CLI key name" "default"
prompt OPERATOR_ADDRESS "Operator Stellar address (G...)" "${ADMIN_ADDRESS:-}"
prompt ASSET            "Deposit asset contract ID" "${DEFAULT_ASSET:-}"
prompt VAULT_NAME       "Vault display name" "US Treasury 6-Month Bill"
prompt VAULT_SYMBOL     "Vault share token symbol" "syUSTB"
prompt RWA_NAME         "RWA underlying asset name" "$VAULT_NAME"
prompt RWA_SYMBOL       "RWA underlying asset symbol" "USTB6M"
prompt RWA_DOCUMENT_URI "RWA document URI (IPFS or HTTPS)" "ipfs://bafybeib..."
prompt MATURITY_DATE    "Maturity date (Unix timestamp, seconds)"
prompt FUNDING_TARGET   "Funding target in stroops (1 USDC = 10000000)" "1000000000"
prompt MAX_DEPOSIT      "Per-user deposit cap in stroops (0 = unlimited)" "0"
prompt EXIT_FEE_BPS     "Early-redemption exit fee in basis points" "100"

# Remaining CreateVaultParams fields, defaulted rather than prompted.
RWA_CATEGORY="${RWA_CATEGORY:-Government Debt}"
EXPECTED_APY_BPS="${EXPECTED_APY_BPS:-0}"          # basis points; 0 = unset
MIN_DEPOSIT="${MIN_DEPOSIT:-0}"                    # 0 = no minimum
FUNDING_DEADLINE="${FUNDING_DEADLINE:-0}"          # 0 = no deadline

I128_MAX="170141183460469231731687303715884105727"

validate_positive_i128() {
    local var_name="$1"
    local value="${!var_name:-}"
    if [[ ! "$value" =~ ^[0-9]+$ ]]; then
        die "Invalid $var_name '$value': must be a positive integer string in base units."
    fi
    if [[ "$value" == "0" ]] || [[ "$value" =~ ^- ]]; then
        die "Invalid $var_name '$value': must be greater than zero."
    fi
    # Equal-length nonnegative decimal strings need lexical comparison to avoid integer overflow.
    # shellcheck disable=SC2071
    if (( ${#value} > ${#I128_MAX} )) ||
       { (( ${#value} == ${#I128_MAX} )) && [[ "$value" > "$I128_MAX" ]]; }; then
        die "Invalid $var_name '$value': exceeds the i128 maximum ($I128_MAX)."
    fi
}

# Validate all amount arguments before any Stellar CLI invocation.
validate_positive_i128 FUNDING_TARGET
validate_positive_i128 MAX_DEPOSIT
validate_positive_i128 MIN_DEPOSIT
validate_positive_i128 EXIT_FEE_BPS
validate_positive_i128 EXPECTED_APY_BPS

echo ""
info "Factory:        $FACTORY_ADDRESS"
info "Network:        $NETWORK"
info "Source account: $SOURCE_ACCOUNT"
info "Operator:       $OPERATOR_ADDRESS"
info "Asset:          $ASSET"
info "Vault name:     $VAULT_NAME ($VAULT_SYMBOL)"
info "RWA:            $RWA_NAME ($RWA_SYMBOL)"
info "Document URI:   $RWA_DOCUMENT_URI"
info "Maturity date:  $MATURITY_DATE  ($(date -d "@$MATURITY_DATE" '+%Y-%m-%d' 2>/dev/null || date -r "$MATURITY_DATE" '+%Y-%m-%d' 2>/dev/null || echo 'date conversion unavailable'))"
info "Funding target: $FUNDING_TARGET stroops"
# shellcheck disable=SC2153
info "Max deposit:    $MAX_DEPOSIT stroops (0 = unlimited)"
info "Exit fee:       ${EXIT_FEE_BPS} bps"
echo ""

# ---------------------------------------------------------------------------
# Invoke factory
# ---------------------------------------------------------------------------

info "Invoking create_single_rwa_vault_full on factory..."

# `create_single_rwa_vault` takes only 9 args and cannot set a funding target,
# minimum deposit, or exit fee. The `_full` variant takes the whole
# CreateVaultParams struct, which is what this script's prompts collect.
VAULT_ADDRESS=$(stellar contract invoke \
    --id "$FACTORY_ADDRESS" \
    --source-account "$SOURCE_ACCOUNT" \
    --network "$NETWORK" \
    -- create_single_rwa_vault_full \
    --caller "$OPERATOR_ADDRESS" \
    --params "{
      \"asset\": \"$ASSET\",
      \"name\": \"$VAULT_NAME\",
      \"symbol\": \"$VAULT_SYMBOL\",
      \"rwa_name\": \"$RWA_NAME\",
      \"rwa_symbol\": \"$RWA_SYMBOL\",
      \"rwa_document_uri\": \"$RWA_DOCUMENT_URI\",
      \"rwa_category\": \"$RWA_CATEGORY\",
      \"expected_apy\": $EXPECTED_APY_BPS,
      \"maturity_date\": $MATURITY_DATE,
      \"funding_deadline\": $FUNDING_DEADLINE,
      \"funding_target\": \"$FUNDING_TARGET\",
      \"min_deposit\": \"$MIN_DEPOSIT\",
      \"max_deposit_per_user\": \"$MAX_DEPOSIT\",
      \"early_redemption_fee_bps\": $EXIT_FEE_BPS
    }")

VAULT_ADDRESS=$(echo "$VAULT_ADDRESS" | tr -d '"[:space:]')

[[ -z "$VAULT_ADDRESS" ]] && die "Vault creation failed — no address returned."
success "Vault deployed at: $VAULT_ADDRESS"

# Append to env file
if [[ -f "$ENV_FILE" ]]; then
    {
        echo ""
        echo "# Vault created $(date -u +"%Y-%m-%dT%H:%M:%SZ")"
        echo "export VAULT_ADDRESS=\"$VAULT_ADDRESS\""
    } >> "$ENV_FILE"
fi

echo ""
echo "============================================================"
echo "  Vault creation complete!"
echo "============================================================"
echo "  VAULT_ADDRESS = $VAULT_ADDRESS"
echo ""
echo "  Next steps:"
echo "    1. Grant operator role on the vault:"
echo "       stellar contract invoke --id $VAULT_ADDRESS \\"
echo "         --source-account $SOURCE_ACCOUNT --network $NETWORK \\"
echo "         -- set_operator --caller $OPERATOR_ADDRESS \\"
echo "         --operator $OPERATOR_ADDRESS --status true"
echo ""
echo "    2. Fund the vault with test tokens:"
echo "       VAULT_ADDRESS=$VAULT_ADDRESS ./scripts/fund-vault.sh"
echo "============================================================"

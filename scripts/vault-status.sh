#!/usr/bin/env bash
# =============================================================================
# vault-status.sh — Read the current state of a SingleRWA vault
#
# Usage:
#   ./scripts/vault-status.sh <VAULT_CONTRACT_ID>
#   ./scripts/vault-status.sh --id <VAULT_CONTRACT_ID> [--network <NETWORK>]
# =============================================================================

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck disable=SC1091
source "$SCRIPT_DIR/lib/common.sh"

VAULT_ADDRESS="${VAULT_ADDRESS:-}"
NETWORK="${NETWORK:-testnet}"
SOURCE_ACCOUNT="${SOURCE_ACCOUNT:-default}"

usage() {
    cat <<EOF
Usage: ./scripts/vault-status.sh <VAULT_CONTRACT_ID> [--network <NETWORK>]
       ./scripts/vault-status.sh --id <VAULT_CONTRACT_ID> [--network <NETWORK>]
       ./scripts/vault-status.sh --help

Simulates read-only calls and prints a vault's state, total assets, total
share supply, current epoch, funding target, and maturity date.

Options:
  --id <CONTRACT_ID>       Vault contract ID (or set VAULT_ADDRESS).
  --network <NETWORK>      Stellar network (default: testnet).
  --source-account <NAME>  Stellar CLI source account (default: default).
  -h, --help               Show this message and exit.

Example:
  ./scripts/vault-status.sh C... --network testnet
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        -h|--help)
            usage
            exit 0
            ;;
        --id)
            [[ $# -ge 2 ]] || die "--id requires a contract ID."
            VAULT_ADDRESS="$2"
            shift
            ;;
        --network)
            [[ $# -ge 2 ]] || die "--network requires a network name."
            NETWORK="$2"
            shift
            ;;
        --source-account)
            [[ $# -ge 2 ]] || die "--source-account requires an account name."
            SOURCE_ACCOUNT="$2"
            shift
            ;;
        -*)
            die "Unknown option '$1'. Try --help."
            ;;
        *)
            [[ -z "$VAULT_ADDRESS" ]] || die "Only one vault contract ID may be provided."
            VAULT_ADDRESS="$1"
            ;;
    esac
    shift
done

[[ -n "$VAULT_ADDRESS" ]] || die "A vault contract ID is required. Try --help."
if [[ ! "$VAULT_ADDRESS" =~ ^C[A-Z2-7]{55}$ ]]; then
    die "Invalid vault contract ID '$VAULT_ADDRESS': expected 56 characters, starting with C and using base32 characters A-Z and 2-7."
fi

command -v stellar >/dev/null 2>&1 || die "'stellar' CLI not found. Install with: cargo install --locked stellar-cli"

query() {
    local label="$1"
    local function="$2"

    printf '%s: ' "$label"
    stellar contract invoke \
        --contract-id "$VAULT_ADDRESS" \
        --source-account "$SOURCE_ACCOUNT" \
        --network "$NETWORK" \
        --send no \
        -- "$function"
}

echo "Vault status ($VAULT_ADDRESS)"
query "State" vault_state
query "Total assets" total_assets
query "Total supply" total_supply
query "Current epoch" current_epoch
query "Funding target" funding_target
query "Maturity date" maturity_date

#!/usr/bin/env bash
# =============================================================================
# list-vaults.sh — List every vault registered with a VaultFactory
#
# Usage:
#   ./scripts/list-vaults.sh <FACTORY_ADDRESS> [options]
#   FACTORY_ADDRESS=<C...> ./scripts/list-vaults.sh [options]
#
# Read-only. Prints each registered vault's address, name, symbol, and status.
# No transactions are sent.
#
# Environment variables:
#   FACTORY_ADDRESS  Contract ID of the deployed vault factory (or pass as $1)
#   NETWORK          Stellar network (default: testnet)
#   SOURCE_ACCOUNT   Stellar CLI key name used for simulation (default: default)
# =============================================================================

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck disable=SC1091
source "$SCRIPT_DIR/lib/common.sh"

NETWORK="${NETWORK:-testnet}"
SOURCE_ACCOUNT="${SOURCE_ACCOUNT:-default}"
FACTORY_ADDRESS="${FACTORY_ADDRESS:-}"

usage() {
    cat <<EOF
Usage: ./scripts/list-vaults.sh <FACTORY_ADDRESS> [options]
       FACTORY_ADDRESS=<C...> ./scripts/list-vaults.sh [options]

Reads the vault registry of a deployed VaultFactory and prints each vault's
address, name, symbol, and status. Read-only; no transactions are sent.

Arguments:
  FACTORY_ADDRESS   Contract ID of the deployed VaultFactory (C...)

Options:
  --network <network>       Stellar network (default: testnet)
  --source-account <key>    Stellar CLI key name used for simulation (default: default)
  -h, --help                Show this message and exit.

Example:
  ./scripts/list-vaults.sh CDVBDO2GW7445HWUITG6E437GZERAUYBG4X5HZRQC2ZEFMV3Y5HGDY52
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --network)
            [[ $# -ge 2 ]] || die "--network requires a value"
            NETWORK="$2"
            shift 2
            ;;
        --source-account)
            [[ $# -ge 2 ]] || die "--source-account requires a value"
            SOURCE_ACCOUNT="$2"
            shift 2
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        --)
            shift
            break
            ;;
        -*)
            die "Unknown option '$1'. Try --help."
            ;;
        *)
            if [[ -z "$FACTORY_ADDRESS" ]]; then
                FACTORY_ADDRESS="$1"
            else
                die "Unexpected argument '$1'. Provide only one FACTORY_ADDRESS."
            fi
            shift
            ;;
    esac
done

[[ -n "$FACTORY_ADDRESS" ]] || die "Missing FACTORY_ADDRESS. Try --help for usage."
if [[ ! "$FACTORY_ADDRESS" =~ ^C[A-Z2-7]{55}$ ]]; then
    die "Invalid FACTORY_ADDRESS '$FACTORY_ADDRESS': must be a 56-character Stellar contract ID starting with C and containing only base32 characters (A-Z, 2-7)."
fi

command -v stellar >/dev/null 2>&1 || die "'stellar' CLI not found. Install with: cargo install --locked stellar-cli"
command -v jq >/dev/null 2>&1 || die "'jq' is required to parse contract results. Install it with your package manager."

info "Factory: $FACTORY_ADDRESS"
info "Network: $NETWORK"

if ! COUNT=$(stellar contract invoke \
    --id "$FACTORY_ADDRESS" \
    --source-account "$SOURCE_ACCOUNT" \
    --network "$NETWORK" \
    --send=no \
    -- get_vault_count 2>/dev/null); then
    die "Could not read the vault count from $FACTORY_ADDRESS."
fi
COUNT=$(printf '%s' "$COUNT" | tr -d '[:space:]')

if [[ ! "$COUNT" =~ ^[0-9]+$ ]]; then
    die "Unexpected vault count response from $FACTORY_ADDRESS: $COUNT"
fi

if [[ "$COUNT" -eq 0 ]]; then
    echo "No vaults are registered in factory $FACTORY_ADDRESS."
    exit 0
fi

info "Found $COUNT registered vault(s)."

if ! VAULTS=$(stellar contract invoke \
    --id "$FACTORY_ADDRESS" \
    --source-account "$SOURCE_ACCOUNT" \
    --network "$NETWORK" \
    --send=no \
    -- get_all_vaults 2>/dev/null); then
    die "Could not read the vault list from $FACTORY_ADDRESS."
fi

if ! printf '%s' "$VAULTS" | jq -e 'type == "array"' >/dev/null 2>&1; then
    die "Could not parse the vault list returned by $FACTORY_ADDRESS."
fi

printf '%-56s  %-32s  %-12s  %s\n' "ADDRESS" "NAME" "SYMBOL" "STATUS"
printf '%-56s  %-32s  %-12s  %s\n' \
    "--------------------------------------------------------------" \
    "--------------------------------" \
    "------------" \
    "------"

listed=0
while IFS= read -r vault; do
    [[ -n "$vault" ]] || continue

    if ! INFO=$(stellar contract invoke \
        --id "$FACTORY_ADDRESS" \
        --source-account "$SOURCE_ACCOUNT" \
        --network "$NETWORK" \
        --send=no \
        -- get_vault_info --vault "$vault" 2>/dev/null); then
        info "Skipping $vault: get_vault_info failed."
        continue
    fi

    if ! printf '%s' "$INFO" | jq -e 'type == "object"' >/dev/null 2>&1; then
        info "Skipping $vault: unexpected get_vault_info response."
        continue
    fi

    name=$(printf '%s' "$INFO" | jq -r '.name // ""')
    symbol=$(printf '%s' "$INFO" | jq -r '.symbol // ""')
    if [[ "$(printf '%s' "$INFO" | jq -r '.active')" == "true" ]]; then
        status="Active"
    else
        status="Inactive"
    fi

    printf '%-56s  %-32s  %-12s  %s\n' "$vault" "$name" "$symbol" "$status"
    listed=$((listed + 1))
done < <(printf '%s' "$VAULTS" | jq -r '.[]')

if [[ "$listed" -eq 0 ]]; then
    echo "No vaults could be read from factory $FACTORY_ADDRESS."
    exit 1
fi

echo ""
echo "Listed $listed vault(s) in factory $FACTORY_ADDRESS."
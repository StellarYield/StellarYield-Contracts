import { Networks, StrKey } from "@stellar/stellar-sdk";

export type NetworkName = "testnet" | "futurenet" | "public" | "local";

const NETWORK_PASSPHRASES: Record<NetworkName, string> = {
  testnet: Networks.TESTNET,
  futurenet: Networks.FUTURENET,
  public: Networks.PUBLIC,
  local: Networks.STANDALONE,
};

const DEFAULT_RPC: Record<NetworkName, string> = {
  testnet: "https://soroban-testnet.stellar.org",
  futurenet: "https://rpc-futurenet.stellar.org",
  public: "https://mainnet.sorobanrpc.com",
  local: "http://localhost:8000/soroban/rpc",
};

const network = (import.meta.env.VITE_STELLAR_NETWORK ?? "testnet") as NetworkName;

if (!(network in NETWORK_PASSPHRASES)) {
  throw new Error(
    `Unknown VITE_STELLAR_NETWORK "${network}". Expected one of: ${Object.keys(
      NETWORK_PASSPHRASES,
    ).join(", ")}`,
  );
}

/** Parse and validate comma-separated vault contract IDs from the build environment. */
export function parseExtraVaults(
  value: string,
  isValidContract: (address: string) => boolean = StrKey.isValidContract,
): string[] {
  const valid: string[] = [];

  for (const rawEntry of value.split(",")) {
    const address = rawEntry.trim();
    if (!address) continue;

    if (!isValidContract(address)) {
      console.warn(
        `Skipping invalid VITE_EXTRA_VAULTS entry "${address}": expected a valid Stellar contract ID (C...)`,
      );
      continue;
    }

    valid.push(address);
  }

  return valid;
}

/** Vault contract IDs pinned via env, shown alongside the factory registry. */
const extraVaults = parseExtraVaults(import.meta.env.VITE_EXTRA_VAULTS ?? "");

export const config = {
  network,
  networkPassphrase: NETWORK_PASSPHRASES[network],
  rpcUrl: import.meta.env.VITE_SOROBAN_RPC_URL || DEFAULT_RPC[network],
  factoryAddress: (import.meta.env.VITE_FACTORY_ADDRESS ?? "").trim(),
  extraVaults,
};

/** True when the app has enough configuration to talk to a deployment. */
export const isConfigured = Boolean(config.factoryAddress) || extraVaults.length > 0;

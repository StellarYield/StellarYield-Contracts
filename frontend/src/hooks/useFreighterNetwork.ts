import { useEffect, useState } from "react";
import { getNetworkDetails } from "@stellar/freighter-api";
import type { NetworkName } from "../config";

export interface FreighterNetworkState {
  /** The network passphrase from Freighter, or null if not yet detected */
  passphrase: string | null;
  /** Human-readable network name from Freighter */
  network: string | null;
  /** True while checking Freighter's network */
  loading: boolean;
  /** Error message if network detection failed */
  error: string | null;
}

/**
 * Detects the network Freighter is currently connected to and returns its
 * passphrase. This allows the app to warn users when their wallet is on a
 * different network than the app's configuration.
 */
export function useFreighterNetwork(walletAddress: string | null): FreighterNetworkState {
  const [state, setState] = useState<FreighterNetworkState>({
    passphrase: null,
    network: null,
    loading: false,
    error: null,
  });

  useEffect(() => {
    // Only check if wallet is connected
    if (!walletAddress) {
      setState({ passphrase: null, network: null, loading: false, error: null });
      return;
    }

    let cancelled = false;

    (async () => {
      setState((prev) => ({ ...prev, loading: true, error: null }));
      try {
        const result = await getNetworkDetails();
        if (cancelled) return;

        if (result.error) {
          setState({
            passphrase: null,
            network: null,
            loading: false,
            error: String(result.error),
          });
          return;
        }

        setState({
          passphrase: result.networkPassphrase || null,
          network: result.network || null,
          loading: false,
          error: null,
        });
      } catch (err) {
        if (!cancelled) {
          setState({
            passphrase: null,
            network: null,
            loading: false,
            error: err instanceof Error ? err.message : "Failed to detect Freighter network",
          });
        }
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [walletAddress]);

  return state;
}

/**
 * Maps a network passphrase to a human-readable network name.
 * Falls back to the passphrase itself if unknown.
 */
export function getNetworkName(passphrase: string): NetworkName | string {
  const PASSPHRASE_TO_NAME: Record<string, NetworkName> = {
    "Test SDF Network ; September 2015": "testnet",
    "Test SDF Future Network ; October 2015": "futurenet",
    "Public Global Stellar Network ; September 2015": "public",
    "Standalone Network ; February 2017": "local",
  };

  return PASSPHRASE_TO_NAME[passphrase] || passphrase;
}

import { config } from "../config";
import { getNetworkName, useFreighterNetwork } from "../hooks/useFreighterNetwork";
import { Notice } from "./ui";

export interface NetworkMismatchWarningProps {
  walletAddress: string | null;
}

/**
 * Displays a warning when the user's Freighter wallet is connected to a
 * different network than the app's configured network. This prevents confusing
 * errors when attempting transactions on the wrong network.
 */
export function NetworkMismatchWarning({ walletAddress }: NetworkMismatchWarningProps) {
  const freighterNetwork = useFreighterNetwork(walletAddress);

  // Only show warning if wallet is connected and we've detected a mismatch
  if (!walletAddress || freighterNetwork.loading || freighterNetwork.error) {
    return null;
  }

  if (
    freighterNetwork.passphrase &&
    freighterNetwork.passphrase !== config.networkPassphrase
  ) {
    const appNetwork = getNetworkName(config.networkPassphrase);
    const walletNetwork = freighterNetwork.network
      ? getNetworkName(freighterNetwork.network)
      : getNetworkName(freighterNetwork.passphrase);

    return (
      <Notice tone="danger" role="alert">
        <strong>Network mismatch:</strong> Your Freighter wallet is connected to{" "}
        <strong>{walletNetwork}</strong>, but this app is configured for{" "}
        <strong>{appNetwork}</strong>. Please switch your wallet network to continue.
      </Notice>
    );
  }

  return null;
}

/**
 * Returns true if the wallet's network matches the app's network, or if we
 * can't determine the wallet's network yet. This prevents blocking actions
 * during the initial network check.
 */
export function useNetworkMatch(walletAddress: string | null): boolean {
  const freighterNetwork = useFreighterNetwork(walletAddress);

  // Allow actions if wallet not connected, still loading, or error detecting
  if (!walletAddress || freighterNetwork.loading || freighterNetwork.error) {
    return true;
  }

  // Block actions if we detected a mismatch
  if (
    freighterNetwork.passphrase &&
    freighterNetwork.passphrase !== config.networkPassphrase
  ) {
    return false;
  }

  // Allow if passphrase matches or not yet detected
  return true;
}

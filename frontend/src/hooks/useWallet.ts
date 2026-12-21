import { useCallback, useEffect, useRef, useState } from "react";
import {
  getAddress,
  isConnected,
  requestAccess,
  setAllowed,
} from "@stellar/freighter-api";
import { describeError } from "../lib/errors";

export interface WalletState {
  address: string | null;
  connecting: boolean;
  error: string | null;
  available: boolean;
  connect: () => Promise<void>;
  disconnect: () => void;
}

/**
 * Freighter connection state. On mount we only check for an *already granted*
 * address so the app never triggers a wallet popup on page load.
 */
export function useWallet(): WalletState {
  const [address, setAddress] = useState<string | null>(null);
  const [connecting, setConnecting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [available, setAvailable] = useState(true);
  const manuallyDisconnected = useRef(false);

  useEffect(() => {
    let cancelled = false;
    let checking = false;

    const syncAccount = async () => {
      if (cancelled || checking || manuallyDisconnected.current) return;
      checking = true;

      try {
        const connected = await isConnected();
        if (cancelled) return;

        if (connected.error || !connected.isConnected) {
          setAvailable(false);
          setAddress(null);
          return;
        }

        setAvailable(true);
        const result = await getAddress();
        if (cancelled) return;

        // getAddress reads Freighter's currently selected, already-authorised
        // account. Polling it keeps the UI in sync even in API versions that
        // do not expose an account-change subscription.
        setAddress(!result.error && result.address ? result.address : null);
      } catch {
        if (!cancelled) {
          setAvailable(false);
          setAddress(null);
        }
      } finally {
        checking = false;
      }
    };

    void syncAccount();
    const interval = window.setInterval(() => void syncAccount(), 2_000);

    return () => {
      cancelled = true;
      window.clearInterval(interval);
    };
  }, []);

  const connect = useCallback(async () => {
    setConnecting(true);
    setError(null);
    try {
      manuallyDisconnected.current = false;
      await setAllowed();
      const result = await requestAccess();
      if (result.error) throw new Error(String(result.error));
      setAddress(result.address);
      setAvailable(true);
    } catch (err) {
      setError(describeError(err));
    } finally {
      setConnecting(false);
    }
  }, []);

  const disconnect = useCallback(() => {
    manuallyDisconnected.current = true;
    setAddress(null);
  }, []);

  return { address, connecting, error, available, connect, disconnect };
}


import {
  useCallback,
  useEffect,
  useState,
  type ReactNode,
} from "react";

import { config, isConfigured } from "./config";

import { useWallet } from "./hooks/useWallet";
import { useVaults } from "./hooks/useVaults";

import { Header } from "./components/Header";
import { Landing } from "./components/Landing";
import { VaultList } from "./components/VaultList";
import { VaultDetail } from "./components/VaultDetail";

import { Card, Notice } from "./components/ui";

// ============================================================
// Types
// ============================================================

type Route =
  | { name: "landing" }
  | { name: "vaults" }
  | { name: "vault"; address: string };

type AppShellProps = {
  route: Route;
  walletAddress: string | null;
  walletError: string | null;
  onSelectVault: (address: string) => void;
  onBack: () => void;
};

type VaultsRouteProps = {
  onSelectVault: (address: string) => void;
};

// ============================================================
// Constants
// ============================================================

const THEME_STORAGE_KEY = "stellaryield-theme";

type Theme = "light" | "dark";

// ============================================================
// Main Application
// ============================================================

export default function App() {
  const [route, setRoute] = useState<Route>({
    name: "landing",
  });

  const wallet = useWallet();

  useTheme();

  // ----------------------------------------------------------
  // Navigation
  // ----------------------------------------------------------

  const goVaults = useCallback(() => {
    setRoute({ name: "vaults" });
  }, []);

  const goLanding = useCallback(() => {
    setRoute({ name: "landing" });
  }, []);

  const selectVault = useCallback((address: string) => {
    setRoute({
      name: "vault",
      address,
    });
  }, []);

  // ----------------------------------------------------------
  // Render
  // ----------------------------------------------------------

  return (
    <>
      <Header
        wallet={wallet}
        onLogoClick={goLanding}
        onLaunch={goVaults}
        showLaunch={route.name === "landing"}
      />

      {route.name === "landing" ? (
        <Landing onLaunch={goVaults} />
      ) : (
        <AppShell
          route={route}
          walletAddress={wallet.address}
          walletError={wallet.error}
          onSelectVault={selectVault}
          onBack={goVaults}
        />
      )}

      <ThemeToggle />
    </>
  );
}

// ============================================================
// Application Shell
// ============================================================

function AppShell({
  route,
  walletAddress,
  walletError,
  onSelectVault,
  onBack,
}: AppShellProps) {
  // ----------------------------------------------------------
  // Deployment Configuration
  // ----------------------------------------------------------

  if (!isConfigured) {
    return <MissingConfig />;
  }

  // ----------------------------------------------------------
  // Main Application Content
  // ----------------------------------------------------------

  return (
    <main>
      {walletError && (
        <div
          className="page"
          style={{ paddingTop: 24 }}
        >
          <Notice tone="danger">
            {walletError}
          </Notice>
        </div>
      )}

      {route.name === "vault" ? (
        <VaultDetail
          vaultAddress={route.address}
          walletAddress={walletAddress}
          onBack={onBack}
        />
      ) : (
        <VaultsRoute
          onSelectVault={onSelectVault}
        />
      )}
    </main>
  );
}

// ============================================================
// Vault Listing Route
// ============================================================

function VaultsRoute({
  onSelectVault,
}: VaultsRouteProps) {
  const {
    vaults,
    loading,
    error,
    reload,
  } = useVaults();

  const handleReload = useCallback(() => {
    void reload();
  }, [reload]);

  return (
    <VaultList
      vaults={vaults}
      loading={loading}
      error={error}
      onSelect={onSelectVault}
      onReload={handleReload}
    />
  );
}

// ============================================================
// Missing Configuration
// ============================================================

/**
 * Displayed when no factory address or vault list
 * is configured for the current deployment.
 */
function MissingConfig() {
  return (
    <main className="page section-tight">
      <Card>
        <div
          className="stack"
          style={{ gap: 16 }}
        >
          <h1 style={{ fontSize: 30 }}>
            No deployment configured
          </h1>

          <p
            className="muted"
            style={{ fontSize: 15 }}
          >
            The app needs a VaultFactory contract ID to
            list vaults. Copy{" "}
            <span className="code">
              .env.example
            </span>{" "}
            to{" "}
            <span className="code">
              .env
            </span>{" "}
            and set{" "}
            <span className="code">
              VITE_FACTORY_ADDRESS
            </span>{" "}
            to the address printed by{" "}
            <span className="code">
              scripts/deploy-testnet.sh
            </span>
            , then restart the dev server.
          </p>

          <Notice tone="info">
            Full instructions — build, deploy, create
            a vault, and fund a test account — are in{" "}
            <span className="code">
              frontend/DEPLOYMENT.md
            </span>
            .
          </Notice>

          <p
            className="faint"
            style={{ fontSize: 13 }}
          >
            Current network: {config.network}
            {" · "}
            RPC: {config.rpcUrl}
          </p>
        </div>
      </Card>
    </main>
  );
}

// ============================================================
// Theme Management
// ============================================================

/**
 * Reads the persisted theme preference.
 *
 * Falls back to the operating system preference
 * when no saved preference exists.
 */
function getInitialTheme(): Theme {
  if (typeof window === "undefined") {
    return "light";
  }

  try {
    const stored = localStorage.getItem(
      THEME_STORAGE_KEY,
    );

    if (stored === "dark" || stored === "light") {
      return stored;
    }
  } catch {
    // Storage may be unavailable.
  }

  const prefersDark = window.matchMedia?.(
    "(prefers-color-scheme: dark)",
  ).matches;

  return prefersDark ? "dark" : "light";
}

/**
 * Applies the selected theme to the document.
 */
function applyTheme(theme: Theme) {
  if (typeof document === "undefined") {
    return;
  }

  document.documentElement.dataset.theme = theme;
}

/**
 * Persists the selected theme.
 */
function persistTheme(theme: Theme) {
  try {
    localStorage.setItem(
      THEME_STORAGE_KEY,
      theme,
    );
  } catch {
    // Continue working if browser storage is unavailable.
  }
}

/**
 * Initializes the application theme.
 */
function useTheme() {
  useEffect(() => {
    const theme = getInitialTheme();

    applyTheme(theme);
  }, []);
}

// ============================================================
// Theme Toggle
// ============================================================

/**
 * Corner light/dark mode toggle.
 *
 * Keeps the document theme and localStorage
 * synchronized with the React state.
 */
function ThemeToggle() {
  const [theme, setTheme] = useState<Theme>(
    getInitialTheme,
  );

  useEffect(() => {
    applyTheme(theme);
    persistTheme(theme);
  }, [theme]);

  const toggleTheme = useCallback(() => {
    setTheme((currentTheme) =>
      currentTheme === "dark"
        ? "light"
        : "dark",
    );
  }, []);

  const nextTheme =
    theme === "dark" ? "light" : "dark";

  return (
    <button
      type="button"
      className="icon-btn theme-toggle"
      onClick={toggleTheme}
      aria-label={`Switch to ${nextTheme} mode`}
      title="Toggle theme"
    >
      {theme === "dark" ? "☀" : "☾"}
    </button>
  );
}

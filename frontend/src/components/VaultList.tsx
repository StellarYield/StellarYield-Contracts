import { useState } from "react";
import type { VaultSummary } from "../hooks/useVaults";
import { formatAmount, formatDate } from "../lib/format";
import { Card, MicroLabel, Notice, Progress, StateBadge } from "./ui";

type SortBy = "totalAssets" | "fundingProgress" | "maturityDate";
type SortDirection = "asc" | "desc";

export function VaultList({
  vaults,
  loading,
  error,
  onSelect,
  onReload,
}: {
  vaults: VaultSummary[];
  loading: boolean;
  error: string | null;
  onSelect: (address: string) => void;
  onReload: () => void;
}) {
  const [sortBy, setSortBy] = useState<SortBy>("totalAssets");
  const [sortDirection, setSortDirection] = useState<SortDirection>("desc");
  const sortedVaults = [...vaults].sort((a, b) => {
    let comparison: number;
    switch (sortBy) {
      case "totalAssets":
        comparison = compareBigInt(a.totalAssets, b.totalAssets);
        break;
      case "fundingProgress":
        comparison = compareFundingProgress(a, b);
        break;
      case "maturityDate":
        comparison = compareBigInt(a.maturityDate, b.maturityDate);
        break;
    }
    return sortDirection === "asc" ? comparison : -comparison;
  });

  return (
    <div className="page section-tight">
      <div
        className="row-between"
        style={{ marginBottom: 28, flexWrap: "wrap" }}
      >
        <div className="stack" style={{ gap: 8 }}>
          <h1 style={{ fontSize: 38 }}>Vaults</h1>
        </div>
        <button className="btn btn-ghost" onClick={onReload} disabled={loading}>
          refresh
        </button>
      </div>

      {error ? <Notice tone="danger">{error}</Notice> : null}

      {!loading && vaults.length > 0 ? (
        <div
          className="row-between"
          style={{ marginBottom: 16, gap: 12, flexWrap: "wrap" }}
        >
          <label className="row-between" style={{ gap: 10 }}>
            <span className="faint">Sort by</span>
            <select
              aria-label="Sort vaults by"
              value={sortBy}
              onChange={(event) => {
                if (isSortBy(event.target.value)) setSortBy(event.target.value);
              }}
              style={{
                padding: "9px 12px",
                border: "1px solid var(--border)",
                borderRadius: 12,
                background: "var(--surface)",
                color: "var(--text)",
                font: "inherit",
              }}
            >
              <option value="totalAssets">Total assets</option>
              <option value="fundingProgress">Funding progress</option>
              <option value="maturityDate">Maturity date</option>
            </select>
          </label>
          <button
            className="btn btn-ghost"
            aria-label="Toggle sort direction"
            onClick={() =>
              setSortDirection((direction) =>
                direction === "asc" ? "desc" : "asc",
              )
            }
          >
            {sortDirection === "asc" ? "Ascending" : "Descending"}
          </button>
        </div>
      ) : null}

      {loading ? (
        <div className="grid grid-2">
          <div className="skeleton" style={{ height: 200 }} />
          <div className="skeleton" style={{ height: 200 }} />
        </div>
      ) : vaults.length === 0 && !error ? (
        <EmptyState />
      ) : (
        <div className="grid grid-2">
          {sortedVaults.map((vault) => (
            <VaultCard key={vault.address} vault={vault} onSelect={onSelect} />
          ))}
        </div>
      )}
    </div>
  );
}

function compareBigInt(a: bigint, b: bigint): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

function isSortBy(value: string): value is SortBy {
  return (
    value === "totalAssets" ||
    value === "fundingProgress" ||
    value === "maturityDate"
  );
}

function compareFundingProgress(a: VaultSummary, b: VaultSummary): number {
  const aTarget = a.fundingTarget > 0n ? a.fundingTarget : 1n;
  const bTarget = b.fundingTarget > 0n ? b.fundingTarget : 1n;
  const aAssets = a.fundingTarget > 0n ? a.totalAssets : 0n;
  const bAssets = b.fundingTarget > 0n ? b.totalAssets : 0n;
  return compareBigInt(aAssets * bTarget, bAssets * aTarget);
}

function VaultCard({
  vault,
  onSelect,
}: {
  vault: VaultSummary;
  onSelect: (address: string) => void;
}) {
  const progress =
    vault.fundingTarget > 0n
      ? Number((vault.totalAssets * 10_000n) / vault.fundingTarget) / 100
      : 0;

  return (
    <Card
      className="vault-card"
      role="button"
      tabIndex={0}
      onClick={() => onSelect(vault.address)}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") onSelect(vault.address);
      }}
    >
      <div className="stack" style={{ gap: 20 }}>
        <div className="row-between" style={{ alignItems: "flex-start" }}>
          <div className="stack" style={{ gap: 4 }}>
            <div className="card-title">{vault.name}</div>
            <div className="faint" style={{ fontSize: 13 }}>
              {vault.symbol}
              {vault.rwaCategory ? ` · ${vault.rwaCategory}` : ""}
            </div>
          </div>
          <StateBadge state={vault.state} />
        </div>

        <div className="grid grid-2" style={{ gap: 12 }}>
          <div className="card-sunken stack" style={{ gap: 6 }}>
            <MicroLabel>Total assets</MicroLabel>
            <strong style={{ fontSize: 17 }} className="mono">
              {formatAmount(vault.totalAssets, vault.assetDecimals)}
            </strong>
          </div>
          <div className="card-sunken stack" style={{ gap: 6 }}>
            <MicroLabel>Expected APY</MicroLabel>
            <strong style={{ fontSize: 17 }} className="accent mono">
              {vault.expectedApy > 0 ? `${vault.expectedApy / 100}%` : "—"}
            </strong>
          </div>
        </div>

        {vault.state === "Funding" && vault.fundingTarget > 0n ? (
          <div className="stack" style={{ gap: 8 }}>
            <div className="row-between">
              <MicroLabel>Funding progress</MicroLabel>
              <span className="faint mono" style={{ fontSize: 12 }}>
                {progress.toFixed(1)}%
              </span>
            </div>
            <Progress percent={progress} />
          </div>
        ) : (
          <div className="row-between">
            <MicroLabel>Maturity</MicroLabel>
            <span className="mono" style={{ fontSize: 13 }}>
              {formatDate(vault.maturityDate)}
            </span>
          </div>
        )}
      </div>
    </Card>
  );
}

function EmptyState() {
  return (
    <Card className="center-text" style={{ padding: 56 }}>
      <div className="stack" style={{ gap: 12, alignItems: "center" }}>
        <div className="card-title">No vaults found</div>
        <p className="muted" style={{ fontSize: 14, maxWidth: 460 }}>
          The factory has no registered SingleRWA vaults yet. Create one with{" "}
          <span className="code">scripts/create-vault.sh</span>, or pin an
          existing vault via <span className="code">VITE_EXTRA_VAULTS</span>.
          See <span className="code">frontend/DEPLOYMENT.md</span> for the full
          walkthrough.
        </p>
      </div>
    </Card>
  );
}

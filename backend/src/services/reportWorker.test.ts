import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../db/index.js", () => ({ query: vi.fn() }));
vi.mock("../logger.js", () => ({
  logger: { info: vi.fn(), error: vi.fn() },
}));

import { query } from "../db/index.js";
import { logger } from "../logger.js";
import { generateVaultReports } from "./reportWorker.js";

const mockQuery = query as ReturnType<typeof vi.fn>;

describe("generateVaultReports", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("generates and caches annual report data", async () => {
    mockQuery.mockImplementation(async (sql: string) => {
      if (sql.includes("SELECT id, contract_id FROM vaults")) {
        return [{ id: 1, contract_id: "VAULT1" }];
      }
      if (sql.includes("FROM epochs")) {
        return [{ epoch_count: "2", total_yield: "300" }];
      }
      if (sql.includes("recorded_at >= $2")) {
        return [{ total_assets: "1000" }];
      }
      if (sql.includes("recorded_at < $2")) {
        return [{ total_assets: "1400" }];
      }
      return [];
    });

    await generateVaultReports(2025);

    const insertCall = mockQuery.mock.calls.find(([sql]) =>
      sql.includes("INSERT INTO cached_reports"),
    );
    expect(insertCall?.[1]).toEqual([
      1,
      2025,
      JSON.stringify({
        year: 2025,
        totalYieldDistributed: "300",
        epochCount: 2,
        averageYieldPerEpoch: "150",
        startTotalAssets: "1000",
        endTotalAssets: "1400",
        netAssetGrowth: "400",
      }),
    ]);
    expect(logger.error).not.toHaveBeenCalled();
  });

  it("logs a report-generation failure and skips caching that report", async () => {
    const failure = new Error("database unavailable");
    mockQuery.mockImplementation(async (sql: string) => {
      if (sql.includes("SELECT id, contract_id FROM vaults")) {
        return [{ id: 1, contract_id: "VAULT1" }];
      }
      if (sql.includes("FROM epochs")) {
        throw failure;
      }
      return [];
    });

    await generateVaultReports(2025);

    expect(logger.error).toHaveBeenCalledWith(
      { err: failure, vaultId: 1, year: 2025 },
      "Failed to generate cached annual report",
    );
    expect(
      mockQuery.mock.calls.some(([sql]) =>
        sql.includes("INSERT INTO cached_reports"),
      ),
    ).toBe(false);
  });
});

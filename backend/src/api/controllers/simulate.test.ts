import { beforeEach, describe, expect, it, vi } from "vitest";
import { StrKey } from "@stellar/stellar-sdk";

vi.mock("../../services/stellar.js", () => ({
  readTotalAssets: vi.fn(),
  readFundingTarget: vi.fn(),
}));
vi.mock("../../db/index.js", () => ({ query: vi.fn() }));
vi.mock("../../cache/redis.js", () => ({
  cacheGet: vi.fn(),
  cacheSet: vi.fn(),
}));
vi.mock("../../logger.js", () => ({
  logger: { level: "info", debug: vi.fn() },
}));

import { query } from "../../db/index.js";
import { cacheGet, cacheSet } from "../../cache/redis.js";
import { readFundingTarget } from "../../services/stellar.js";
import { simulateMultiOperation } from "./simulate.js";

const contractId = StrKey.encodeContract(Buffer.alloc(32, 1));

function makeContext(body: unknown = {}) {
  const req = {
    params: { contractId },
    body,
  } as any;
  const res = {
    status: vi.fn().mockReturnThis(),
    json: vi.fn().mockReturnThis(),
  } as any;
  return { req, res, next: vi.fn() };
}

describe("simulateMultiOperation", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    (cacheGet as ReturnType<typeof vi.fn>).mockResolvedValue(null);
    (cacheSet as ReturnType<typeof vi.fn>).mockResolvedValue(undefined);
    (readFundingTarget as ReturnType<typeof vi.fn>).mockResolvedValue(2000n);
  });

  it("returns a successful simulated operation with RPC mocked", async () => {
    (query as ReturnType<typeof vi.fn>).mockResolvedValue([
      { id: 1, state: "Active", total_assets: "1000", total_supply: "100" },
    ]);
    const { req, res, next } = makeContext({
      operations: [{ type: "deposit", params: { amount: "100" } }],
    });

    await simulateMultiOperation(req, res, next);

    expect(next).not.toHaveBeenCalled();
    expect(res.json).toHaveBeenCalledWith([
      expect.objectContaining({ operationType: "deposit", success: true }),
    ]);
  });

  it("returns a contract operation error", async () => {
    (query as ReturnType<typeof vi.fn>).mockResolvedValue([
      { id: 1, state: "Active", total_assets: "1000", total_supply: "100" },
    ]);
    const { req, res, next } = makeContext({
      operations: [{ type: "deposit", params: { amount: "not-an-integer" } }],
    });

    await simulateMultiOperation(req, res, next);

    expect(next).not.toHaveBeenCalled();
    expect(res.json).toHaveBeenCalledWith([
      expect.objectContaining({
        operationType: "deposit",
        success: false,
        error: expect.any(String),
      }),
    ]);
  });

  it("rejects invalid input", async () => {
    const { req, res, next } = makeContext({
      operations: [],
    });

    await simulateMultiOperation(req, res, next);

    expect(res.status).toHaveBeenCalledWith(400);
    expect(res.json).toHaveBeenCalledWith(
      expect.objectContaining({ error: "BadRequest" }),
    );
  });
});

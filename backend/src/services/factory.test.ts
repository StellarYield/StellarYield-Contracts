import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../db/index.js", () => ({ query: vi.fn() }));

import { query } from "../db/index.js";
import { getCurrentFactoryWasmHash } from "./factory.js";

const mockQuery = query as ReturnType<typeof vi.fn>;

describe("getCurrentFactoryWasmHash", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("returns the latest factory WASM hash", async () => {
    mockQuery.mockResolvedValue([{ new_hash: "abc123" }]);

    await expect(getCurrentFactoryWasmHash()).resolves.toBe("abc123");
    expect(mockQuery).toHaveBeenCalledOnce();
  });

  it("returns null when no update event is recorded", async () => {
    mockQuery.mockResolvedValue([]);

    await expect(getCurrentFactoryWasmHash()).resolves.toBeNull();
  });
});

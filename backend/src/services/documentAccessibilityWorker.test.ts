import { EventEmitter } from "events";
import { beforeEach, describe, expect, it, vi } from "vitest";

const { httpRequest } = vi.hoisted(() => ({ httpRequest: vi.fn() }));

vi.mock("../db/index.js", () => ({ query: vi.fn() }));
vi.mock("../logger.js", () => ({
  logger: { info: vi.fn(), warn: vi.fn(), error: vi.fn() },
}));
vi.mock("http", () => ({
  default: { request: httpRequest },
}));
vi.mock("https", () => ({
  default: { request: httpRequest },
}));

import { query } from "../db/index.js";
import { processDocumentAccessibilityCheck } from "./documentAccessibilityWorker.js";

const mockQuery = query as ReturnType<typeof vi.fn>;

function requestWith(outcome: "reachable" | "unreachable" | "timeout" | "error") {
  return (_url: string, _options: unknown, callback: (res: { statusCode?: number }) => void) => {
    const req = new EventEmitter() as EventEmitter & {
      destroy: ReturnType<typeof vi.fn>;
      end: ReturnType<typeof vi.fn>;
    };
    req.destroy = vi.fn();
    req.end = vi.fn(() => {
      if (outcome === "timeout") req.emit("timeout");
      if (outcome === "error") req.emit("error", new Error("unreachable"));
      if (outcome === "reachable") callback({ statusCode: 200 });
      if (outcome === "unreachable") callback({ statusCode: 404 });
    });
    return req;
  };
}

describe("processDocumentAccessibilityCheck", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("records a reachable URI", async () => {
    mockQuery.mockResolvedValueOnce([{ id: 1, contract_id: "VAULT1", rwa_document_uri: "https://example.com/doc" }]);
    mockQuery.mockResolvedValueOnce([]);
    httpRequest.mockImplementation(requestWith("reachable"));

    await processDocumentAccessibilityCheck();

    expect(mockQuery.mock.calls[1][1]).toEqual([true, 1]);
  });

  it("records an unreachable URI", async () => {
    mockQuery.mockResolvedValueOnce([{ id: 2, contract_id: "VAULT2", rwa_document_uri: "https://example.com/missing" }]);
    mockQuery.mockResolvedValueOnce([]);
    httpRequest.mockImplementation(requestWith("unreachable"));

    await processDocumentAccessibilityCheck();

    expect(mockQuery.mock.calls[1][1]).toEqual([false, 2]);
  });

  it("records a timeout", async () => {
    mockQuery.mockResolvedValueOnce([{ id: 3, contract_id: "VAULT3", rwa_document_uri: "https://example.com/slow" }]);
    mockQuery.mockResolvedValueOnce([]);
    httpRequest.mockImplementation(requestWith("timeout"));

    await processDocumentAccessibilityCheck();

    expect(mockQuery.mock.calls[1][1]).toEqual([false, 3]);
  });
});

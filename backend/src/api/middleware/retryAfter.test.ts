import { describe, expect, it, vi } from "vitest";
import type { Response } from "express";
import { setRetryAfter } from "./retryAfter.js";

function makeResponse() {
  const res = {
    set: vi.fn(),
    status: vi.fn(),
    json: vi.fn(),
  } as unknown as Response;
  (res.status as ReturnType<typeof vi.fn>).mockReturnValue(res);
  (res.json as ReturnType<typeof vi.fn>).mockReturnValue(res);
  return res;
}

describe("Retry-After middleware", () => {
  it("sets the header on 429 responses", () => {
    const res = makeResponse();
    setRetryAfter(res, 12);
    res.status(429).json({ error: "TooManyRequests" });

    expect(res.set).toHaveBeenCalledWith("Retry-After", "12");
  });

  it("sets the header on 503 responses", () => {
    const res = makeResponse();
    setRetryAfter(res, 30);
    res.status(503).json({ error: "ServiceUnavailable" });

    expect(res.set).toHaveBeenCalledWith("Retry-After", "30");
  });

  it("does not set the header on other status codes", () => {
    const res = makeResponse();
    res.status(200).json({ ok: true });

    expect(res.set).not.toHaveBeenCalled();
  });
});

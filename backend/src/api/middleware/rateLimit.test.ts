import { afterEach, describe, expect, it, vi } from "vitest";
import express from "express";
import request from "supertest";
import { perKeyLimiter } from "./rateLimit.js";

function buildApp() {
  const app = express();
  app.use(perKeyLimiter(1));
  app.get("/", (_req, res) => res.json({ ok: true }));
  return app;
}

afterEach(() => {
  vi.useRealTimers();
});

describe("perKeyLimiter", () => {
  it("allows requests under the limit, rejects the first request over the limit, and resets", async () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date("2026-01-01T00:00:00Z"));

    const app = buildApp();
    const first = await request(app).get("/");
    expect(first.status).toBe(200);

    const over = await request(app).get("/");
    expect(over.status).toBe(429);
    expect(over.body).toEqual({ error: "TooManyRequests", message: "Rate limit exceeded" });

    await vi.advanceTimersByTimeAsync(60_001);
    const reset = await request(app).get("/");
    expect(reset.status).toBe(200);
  });
});

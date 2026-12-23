import { describe, expect, it, vi } from "vitest";
import type { NextFunction, Request, Response } from "express";
import {
  getCurrentMethod,
  getCurrentRoute,
  requestContext,
} from "./requestContext.js";

describe("requestContext middleware", () => {
  it("makes context values readable in downstream handlers", async () => {
    let route: string | null = null;
    let method: string | null = null;
    const req = { originalUrl: "/vaults/123", method: "post" } as Request;

    requestContext(req, {} as Response, (async () => {
      await Promise.resolve();
      route = getCurrentRoute();
      method = getCurrentMethod();
    }) as NextFunction);

    await Promise.resolve();
    expect(route).toBe("/vaults/123");
    expect(method).toBe("POST");
  });

  it("does not leak context between concurrent requests", async () => {
    let resolveFirst!: () => void;
    let resolveSecond!: () => void;
    const firstGate = new Promise<void>((resolve) => { resolveFirst = resolve; });
    const secondGate = new Promise<void>((resolve) => { resolveSecond = resolve; });
    const values: Record<string, string | null> = {};

    const next = (key: string, gate: Promise<void>) =>
      (async () => {
        await gate;
        values[key] = `${getCurrentMethod()} ${getCurrentRoute()}`;
      }) as NextFunction;

    requestContext(
      { originalUrl: "/first", method: "get" } as Request,
      {} as Response,
      next("first", firstGate),
    );
    requestContext(
      { originalUrl: "/second", method: "post" } as Request,
      {} as Response,
      next("second", secondGate),
    );

    resolveSecond();
    await secondGate;
    resolveFirst();
    await firstGate;
    await Promise.resolve();

    expect(values).toEqual({
      first: "GET /first",
      second: "POST /second",
    });
  });
});

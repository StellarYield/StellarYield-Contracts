import { describe, expect, it } from "vitest";
import express from "express";
import request from "supertest";
import { enforceJsonContentType } from "./enforceJsonContentType.js";

function buildApp() {
  const app = express();
  app.use(enforceJsonContentType());
  app.post("/", (_req, res) => res.json({ ok: true }));
  app.put("/", (_req, res) => res.json({ ok: true }));
  app.patch("/", (_req, res) => res.json({ ok: true }));
  app.get("/", (_req, res) => res.json({ ok: true }));
  app.delete("/", (_req, res) => res.json({ ok: true }));
  return app;
}

describe("enforceJsonContentType", () => {
  it("allows a JSON body", async () => {
    const res = await request(buildApp()).post("/").set("Content-Type", "application/json").send({ ok: true });
    expect(res.status).toBe(200);
  });

  it("rejects a non-JSON body", async () => {
    const res = await request(buildApp()).post("/").set("Content-Type", "text/plain").send("not json");
    expect(res.status).toBe(415);
    expect(res.body).toEqual({
      error: "UnsupportedMediaType",
      message: "Content-Type must be application/json",
      accepted: ["application/json"],
    });
  });

  it("allows a missing body", async () => {
    const res = await request(buildApp()).post("/");
    expect(res.status).toBe(200);
  });

  it.each(["get", "delete"] as const)("skips %s requests", async (method) => {
    const res = await request(buildApp())[method]("/").set("Content-Type", "text/plain");
    expect(res.status).toBe(200);
  });
});

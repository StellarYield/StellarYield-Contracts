import { beforeEach, describe, expect, it, vi } from "vitest";
import { generateCodeSnippet } from "./codegen.js";

function makeRes() {
  return {
    status: vi.fn().mockReturnThis(),
    json: vi.fn().mockReturnThis(),
  } as any;
}

function makeReq(body: unknown, host = "api.stellaryield.test") {
  return {
    body,
    protocol: "https",
    get: vi.fn((name: string) => (name.toLowerCase() === "host" ? host : undefined)),
  } as any;
}

const next = vi.fn();

beforeEach(() => {
  next.mockClear();
});

describe("POST /api/v1/codegen controller (#1593)", () => {
  it("returns a TypeScript snippet for a documented GET route", () => {
    const res = makeRes();

    generateCodeSnippet(
      makeReq({
        route: "/api/v1/vaults/{contractId}",
        method: "GET",
        params: { contractId: "CABC123" },
        language: "typescript",
      }),
      res,
      next,
    );

    expect(res.status).toHaveBeenCalledWith(200);
    expect(res.json).toHaveBeenCalledWith(
      expect.objectContaining({
        language: "typescript",
        method: "GET",
        url: "https://api.stellaryield.test/api/v1/vaults/CABC123",
        snippet: expect.stringContaining(
          'fetch("https://api.stellaryield.test/api/v1/vaults/CABC123"',
        ),
      }),
    );
    expect(next).not.toHaveBeenCalled();
  });

  it("returns a curl command for a documented GET route", () => {
    const res = makeRes();

    generateCodeSnippet(
      makeReq({
        route: "/api/v1/vaults/{contractId}",
        method: "GET",
        params: { contractId: "CABC123" },
        language: "curl",
      }),
      res,
      next,
    );

    expect(res.status).toHaveBeenCalledWith(200);
    expect(res.json).toHaveBeenCalledWith(
      expect.objectContaining({
        language: "curl",
        method: "GET",
        url: "https://api.stellaryield.test/api/v1/vaults/CABC123",
        snippet: expect.stringContaining("curl -X GET 'https://api.stellaryield.test/api/v1/vaults/CABC123'"),
      }),
    );
    expect(next).not.toHaveBeenCalled();
  });

  it.each(["typescript", "curl"] as const)(
    "returns a %s snippet for a documented POST route with auth and body",
    (language) => {
      const res = makeRes();

      generateCodeSnippet(
        makeReq({
          route: "/api/v1/webhooks",
          method: "POST",
          params: { url: "https://example.com/hook", events: ["deposit"] },
          language,
        }),
        res,
        next,
      );

      expect(res.status).toHaveBeenCalledWith(200);
      const body = res.json.mock.calls[0][0];
      expect(body).toEqual(
        expect.objectContaining({
          language,
          method: "POST",
          url: "https://api.stellaryield.test/api/v1/webhooks",
        }),
      );
      expect(body.snippet).toContain("Authorization");
      expect(body.snippet).toContain("https://example.com/hook");

      if (language === "curl") {
        expect(body.snippet).toContain('-H "Authorization: Bearer $STELLARYIELD_API_KEY"');
        expect(body.snippet).toContain(
          `-d '{"url":"https://example.com/hook","events":["deposit"]}'`,
        );
      } else {
        expect(body.snippet).toContain(
          '"Authorization": `Bearer ${process.env.STELLARYIELD_API_KEY}`,',
        );
        expect(body.snippet).toContain('"url": "https://example.com/hook"');
      }
      expect(next).not.toHaveBeenCalled();
    },
  );

  it("returns 400 for an unsupported language", () => {
    const res = makeRes();

    generateCodeSnippet(
      makeReq({ route: "/api/v1/vaults", method: "GET", language: "python" }),
      res,
      next,
    );

    expect(res.status).toHaveBeenCalledWith(400);
    const body = res.json.mock.calls[0][0];
    expect(body.error).toBe("ValidationError");
    expect(body.issues).toEqual(
      expect.arrayContaining([expect.objectContaining({ path: ["language"] })]),
    );
    expect(next).not.toHaveBeenCalled();
  });

  it("returns 400 when required fields are missing", () => {
    const res = makeRes();

    generateCodeSnippet(makeReq({ language: "curl" }), res, next);

    expect(res.status).toHaveBeenCalledWith(400);
    const body = res.json.mock.calls[0][0];
    expect(body.error).toBe("ValidationError");
    expect(body.issues).toEqual(
      expect.arrayContaining([
        expect.objectContaining({ path: ["route"] }),
        expect.objectContaining({ path: ["method"] }),
      ]),
    );
    expect(next).not.toHaveBeenCalled();
  });

  it("returns 404 when the path exists but the method is not documented", () => {
    const res = makeRes();

    generateCodeSnippet(
      makeReq({ route: "/api/v1/vaults", method: "DELETE", language: "curl" }),
      res,
      next,
    );

    expect(res.status).toHaveBeenCalledWith(404);
    expect(res.json).toHaveBeenCalledWith(
      expect.objectContaining({
        error: "NotFound",
        message: "No documented route matches DELETE /api/v1/vaults",
      }),
    );
    expect(next).not.toHaveBeenCalled();
  });

  it("returns 404 for an undocumented route", () => {
    const res = makeRes();

    generateCodeSnippet(
      makeReq({ route: "/api/v1/not-a-real-route", method: "GET", language: "curl" }),
      res,
      next,
    );

    expect(res.status).toHaveBeenCalledWith(404);
    expect(res.json).toHaveBeenCalledWith(
      expect.objectContaining({
        error: "NotFound",
        message: "No documented route matches GET /api/v1/not-a-real-route",
      }),
    );
    expect(next).not.toHaveBeenCalled();
  });
});
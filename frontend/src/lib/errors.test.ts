import { beforeEach, describe, expect, it, vi } from "vitest";
import { describeContractError } from "@stellaryield/sdk";
import { describeError } from "./errors";

vi.mock("@stellaryield/sdk", () => ({
  describeContractError: vi.fn((code: number) => `Contract error ${code}`),
}));

const contractError = vi.mocked(describeContractError);

describe("describeError", () => {
  beforeEach(() => {
    contractError.mockClear();
  });

  it.each([
    ["trustline", "Trustline entry is missing", "This account has no trustline for the vault's asset. Add the asset in your wallet before depositing."],
    ["declined", "User declined the transaction", "Transaction was declined in the wallet."],
    ["Freighter missing", "Freighter is not installed", "Freighter wallet is not available. Install it and reload the page."],
    ["insufficient balance", "txInsufficientBalance", "Account balance is too low to cover this transaction."],
    ["account not found", "Account not found on this network", "Account not found on this network. Fund it with the friendbot first."],
  ])("describes %s errors", (_name, input, expected) => {
    expect(describeError(input)).toBe(expected);
    expect(contractError).not.toHaveBeenCalled();
  });

  it("maps Soroban contract error codes through describeContractError", () => {
    expect(describeError("Simulation failed: Error(Contract, #42)")).toBe("Contract error 42");
    expect(contractError).toHaveBeenCalledWith(42);
  });

  it("truncates multi-line diagnostics to the first line", () => {
    expect(describeError("Simulation failed on line one\nsensitive detail\nmore detail")).toBe("Simulation failed on line one");
  });

  it("limits an unfamiliar first line to 240 characters", () => {
    const firstLine = "x".repeat(300);
    expect(describeError(`${firstLine}\nsecond line`)).toBe("x".repeat(240));
  });

  it("accepts Error instances as well as strings", () => {
    expect(describeError(new Error("User rejected request"))).toBe("Transaction was declined in the wallet.");
  });
});

import { describe, it, expect } from "vitest";
import { scValToNative } from "@stellar/stellar-sdk";
import { SingleRwaVaultClient } from "./single-rwa-vault-client.js";
import type { SorobanOperation } from "./transaction.js";

const CONTRACT_ID = "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAD2KM";
const ADDR = "GAAZI4TCR3TY5OJHCTJC2A4QSY6CJWJH5IAJTGKIN2ER7LBNVKOCCWN7";

/** Decode the contract method name and native argument values from a built operation. */
function invoked(op: SorobanOperation): { method: string; args: unknown[] } {
  const invoke = op.body().invokeHostFunctionOp().hostFunction().invokeContract();
  return {
    method: String(invoke.functionName()),
    args: invoke.args().map((arg) => scValToNative(arg)),
  };
}

describe("SingleRwaVaultClient views", () => {
  const client = new SingleRwaVaultClient(CONTRACT_ID);

  it("builds capacity view operations", () => {
    expect(client.maxDepositHeadroom(ADDR)).toBeDefined();
    expect(client.lockUpRemaining(ADDR)).toBeDefined();
    expect(client.sharePriceBps()).toBeDefined();
  });

  it("builds claim preview view operations", () => {
    expect(client.pendingYieldBreakdown(ADDR, 10)).toBeDefined();
    expect(client.previewClaimYieldRange(ADDR, 1, 5)).toBeDefined();
    expect(client.estimateClaimCostHint(ADDR)).toBeDefined();
  });

  it("builds eligibility view operations", () => {
    expect(client.canDeposit(ADDR, 1000n)).toBeDefined();
    expect(client.canRedeem(ADDR, 500n)).toBeDefined();
    expect(client.canWithdraw(ADDR, 1000n)).toBeDefined();
    expect(client.canRequestEarlyRedemption(ADDR, 200n)).toBeDefined();
  });
});

describe("SingleRwaVaultClient epoch history views", () => {
  const client = new SingleRwaVaultClient(CONTRACT_ID);

  it("getEpochRange invokes get_epoch_range with start and end", () => {
    expect(invoked(client.getEpochRange(1, 5))).toEqual({
      method: "get_epoch_range",
      args: [1, 5],
    });
  });

  it("convertToShares invokes convert_to_shares with assets", () => {
    expect(invoked(client.convertToShares(1200n))).toEqual({
      method: "convert_to_shares",
      args: [1200n],
    });
  });

  it("convertToAssets invokes convert_to_assets with shares", () => {
    expect(invoked(client.convertToAssets(800n))).toEqual({
      method: "convert_to_assets",
      args: [800n],
    });
  });

  it("getEpochMetadata invokes get_epoch_metadata with the epoch", () => {
    expect(invoked(client.getEpochMetadata(3))).toEqual({
      method: "get_epoch_metadata",
      args: [3],
    });
  });

  it("pricePerShareHistory invokes price_per_share_history with the epoch", () => {
    expect(invoked(client.pricePerShareHistory(2))).toEqual({
      method: "price_per_share_history",
      args: [2],
    });
  });

  it("freezeFlags and setFreezeFlags invoke freeze_flags and set_freeze_flags", () => {
    expect(invoked(client.freezeFlags())).toEqual({
      method: "freeze_flags",
      args: [],
    });
    const { method, args } = invoked(client.setFreezeFlags(ADDR, 3));
    expect(method).toBe("set_freeze_flags");
    expect(String(args[0])).toBe(ADDR);
    expect(args[1]).toBe(3);
  });

  it("pro-rata emergency methods invoke expected contract entrypoints", () => {
    const enable = invoked(client.emergencyEnableProRata(ADDR));
    expect(enable.method).toBe("emergency_enable_pro_rata");
    expect(enable.args.map(String)).toEqual([ADDR]);

    const claim = invoked(client.emergencyClaim(ADDR));
    expect(claim.method).toBe("emergency_claim");
    expect(claim.args.map(String)).toEqual([ADDR]);

    const pending = invoked(client.pendingEmergencyClaim(ADDR));
    expect(pending.method).toBe("pending_emergency_claim");
    expect(pending.args.map(String)).toEqual([ADDR]);
  });
});

describe("SingleRwaVaultClient timelock actions", () => {
  const client = new SingleRwaVaultClient(CONTRACT_ID);

  it("proposeAction invokes propose_action with caller, actionType, and data", () => {
    const data = new Uint8Array([1, 2, 3]);
    const { method, args } = invoked(client.proposeAction(ADDR, "Upgrade", data));
    expect(method).toBe("propose_action");
    expect(String(args[0])).toBe(ADDR);
    expect(args[1]).toEqual(["Upgrade"]);
    expect(Array.from(args[2] as Uint8Array)).toEqual([1, 2, 3]);
  });

  it("executeAction invokes execute_action with caller and actionId", () => {
    const { method, args } = invoked(client.executeAction(ADDR, 7));
    expect(method).toBe("execute_action");
    expect([String(args[0]), args[1]]).toEqual([ADDR, 7]);
  });

  it("cancelAction invokes cancel_action with caller and actionId", () => {
    const { method, args } = invoked(client.cancelAction(ADDR, 7));
    expect(method).toBe("cancel_action");
    expect([String(args[0]), args[1]]).toEqual([ADDR, 7]);
  });

  it("getTimelockAction invokes get_timelock_action with actionId", () => {
    expect(invoked(client.getTimelockAction(7))).toEqual({
      method: "get_timelock_action",
      args: [7],
    });
  });
});

describe("SingleRwaVaultClient transfer exemptions", () => {
  const client = new SingleRwaVaultClient(CONTRACT_ID);

  it("setTransferExempt invokes set_transfer_exempt with caller, address, and exempt", () => {
    const { method, args } = invoked(client.setTransferExempt(ADDR, ADDR, true));
    expect(method).toBe("set_transfer_exempt");
    expect([String(args[0]), String(args[1]), args[2]]).toEqual([ADDR, ADDR, true]);
  });

  it("isTransferExempt invokes is_transfer_exempt with address", () => {
    const { method, args } = invoked(client.isTransferExempt(ADDR));
    expect(method).toBe("is_transfer_exempt");
    expect(args.map(String)).toEqual([ADDR]);
  });

  it("getTransferExemptAddresses invokes get_transfer_exempt_addresses without arguments", () => {
    expect(invoked(client.getTransferExemptAddresses())).toEqual({
      method: "get_transfer_exempt_addresses",
      args: [],
    });
  });
});

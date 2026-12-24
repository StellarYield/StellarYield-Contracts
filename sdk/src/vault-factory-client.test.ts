import { describe, it, expect } from "vitest";
import { nativeToScVal, scValToNative } from "@stellar/stellar-sdk";
import { VaultFactoryClient } from "./vault-factory-client.js";
import type { SorobanOperation } from "./transaction.js";
import type { BatchVaultParams } from "./types.js";

const CONTRACT_ID = "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAD2KM";
const ADDR = "GAAZI4TCR3TY5OJHCTJC2A4QSY6CJWJH5IAJTGKIN2ER7LBNVKOCCWN7";
const WASM_HASH = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

const BATCH_PARAMS: BatchVaultParams = {
  asset: ADDR,
  name: "Real Estate Vault",
  symbol: "REV",
  rwa_name: "Downtown Office",
  rwa_symbol: "DTO",
  rwa_document_uri: "ipfs://downtown-office",
  rwa_category: "RealEstate",
  expected_apy: 850,
  maturity_date: 1_800_000_000n,
  funding_deadline: 1_750_000_000n,
  funding_target: 1_000_000n,
  min_deposit: 100n,
  max_deposit_per_user: 10_000n,
  early_redemption_fee_bps: 125,
};

const SECOND_BATCH_PARAMS: BatchVaultParams = {
  asset: ADDR,
  name: "Municipal Bond Vault",
  symbol: "MBV",
  rwa_name: "City Infrastructure Bond",
  rwa_symbol: "CIB",
  rwa_document_uri: "ipfs://city-bond",
  rwa_category: "Bonds",
  expected_apy: 625,
  maturity_date: 1_900_000_000n,
  funding_deadline: 1_850_000_000n,
  funding_target: 5_000_000n,
  min_deposit: 500n,
  max_deposit_per_user: 50_000n,
  early_redemption_fee_bps: 75,
};

/** Decode the contract method name and native argument values from an operation. */
function invoked(op: SorobanOperation): { method: string; args: unknown[] } {
  const invoke = op.body().invokeHostFunctionOp().hostFunction().invokeContract();
  return {
    method: String(invoke.functionName()),
    args: invoke.args().map((arg) => scValToNative(arg)),
  };
}

/** Assert every field in a decoded BatchVaultParams struct. */
function expectBatchVaultFields(value: unknown, expected: BatchVaultParams): void {
  const decoded = value as Record<string, unknown>;
  expect({
    asset: String(decoded.asset),
    name: decoded.name,
    symbol: decoded.symbol,
    rwa_name: decoded.rwa_name,
    rwa_symbol: decoded.rwa_symbol,
    rwa_document_uri: decoded.rwa_document_uri,
    rwa_category: decoded.rwa_category,
    expected_apy: decoded.expected_apy,
    maturity_date: decoded.maturity_date,
    funding_deadline: decoded.funding_deadline,
    funding_target: decoded.funding_target,
    min_deposit: decoded.min_deposit,
    max_deposit_per_user: decoded.max_deposit_per_user,
    early_redemption_fee_bps: decoded.early_redemption_fee_bps,
  }).toEqual(expected);
}

describe("VaultFactoryClient", () => {
  const client = new VaultFactoryClient(CONTRACT_ID);

  it("createSingleRwaVault invokes create_single_rwa_vault with each encoded argument", () => {
    const { method, args } = invoked(client.createSingleRwaVault({
      caller: ADDR,
      asset: ADDR,
      name: "Yield Share",
      symbol: "YLD",
      rwaName: "Office Building",
      rwaSymbol: "OFF",
      rwaDocumentUri: "ipfs://office",
      maturityDate: 1_800_000_000n,
    }));

    expect(method).toBe("create_single_rwa_vault");
    expect([String(args[0]), String(args[1]), ...args.slice(2)]).toEqual([
      ADDR,
      ADDR,
      "Yield Share",
      "YLD",
      "Office Building",
      "OFF",
      "ipfs://office",
      1_800_000_000n,
    ]);
  });

  it("createSingleRwaVaultFull invokes create_single_rwa_vault_full with caller and encoded fields", () => {
    const { method, args } = invoked(client.createSingleRwaVaultFull({
      caller: ADDR,
      params: BATCH_PARAMS,
    }));

    expect(method).toBe("create_single_rwa_vault_full");
    expect(String(args[0])).toBe(ADDR);
    expectBatchVaultFields(args[1], BATCH_PARAMS);
  });

  it("batchCreateVaults invokes batch_create_vaults with every field from each entry", () => {
    const { method, args } = invoked(client.batchCreateVaults({
      caller: ADDR,
      params: [BATCH_PARAMS, SECOND_BATCH_PARAMS],
    }));

    expect(method).toBe("batch_create_vaults");
    expect(String(args[0])).toBe(ADDR);
    const decoded = args[1] as unknown[];
    expect(decoded).toHaveLength(2);
    expectBatchVaultFields(decoded[0], BATCH_PARAMS);
    expectBatchVaultFields(decoded[1], SECOND_BATCH_PARAMS);
  });

  it("createAggregatorVault invokes create_aggregator_vault with caller, asset, name, and symbol", () => {
    const { method, args } = invoked(client.createAggregatorVault({
      caller: ADDR,
      asset: ADDR,
      name: "Aggregator Vault",
      symbol: "AGG",
    }));

    expect(method).toBe("create_aggregator_vault");
    expect([String(args[0]), String(args[1]), ...args.slice(2)]).toEqual([
      ADDR,
      ADDR,
      "Aggregator Vault",
      "AGG",
    ]);
  });

  it("removeVault invokes remove_vault with caller and vault", () => {
    const { method, args } = invoked(client.removeVault({ caller: ADDR, vault: ADDR }));
    expect(method).toBe("remove_vault");
    expect(args.map(String)).toEqual([ADDR, ADDR]);
  });

  it("setVaultStatus invokes set_vault_status with caller, vault, and active", () => {
    const { method, args } = invoked(client.setVaultStatus({
      caller: ADDR,
      vault: ADDR,
      active: false,
    }));
    expect(method).toBe("set_vault_status");
    expect([String(args[0]), String(args[1]), args[2]]).toEqual([ADDR, ADDR, false]);
  });

  it("getAllVaults invokes get_all_vaults without arguments", () => {
    expect(invoked(client.getAllVaults())).toEqual({ method: "get_all_vaults", args: [] });
  });

  it("getSingleRwaVaults invokes get_single_rwa_vaults without arguments", () => {
    expect(invoked(client.getSingleRwaVaults())).toEqual({ method: "get_single_rwa_vaults", args: [] });
  });

  it("getVaultInfo invokes get_vault_info with the vault address", () => {
    const { method, args } = invoked(client.getVaultInfo(ADDR));
    expect(method).toBe("get_vault_info");
    expect(args.map(String)).toEqual([ADDR]);
  });

  it("isRegisteredVault invokes is_registered_vault with the vault address", () => {
    const { method, args } = invoked(client.isRegisteredVault(ADDR));
    expect(method).toBe("is_registered_vault");
    expect(args.map(String)).toEqual([ADDR]);
  });

  it("getVaultCount invokes get_vault_count without arguments", () => {
    expect(invoked(client.getVaultCount())).toEqual({ method: "get_vault_count", args: [] });
  });

  it("getActiveVaults invokes get_active_vaults without arguments", () => {
    expect(invoked(client.getActiveVaults())).toEqual({ method: "get_active_vaults", args: [] });
  });

  it("getVaultsByAsset invokes get_vaults_by_asset with the asset address", () => {
    const { method, args } = invoked(client.getVaultsByAsset(ADDR));
    expect(method).toBe("get_vaults_by_asset");
    expect(args.map(String)).toEqual([ADDR]);
  });

  it("getVaultsPaginated invokes get_vaults_paginated with u32 offset and limit", () => {
    const { method, args } = invoked(client.getVaultsPaginated(12, 34));
    expect(method).toBe("get_vaults_paginated");
    expect(args).toEqual([12, 34]);
  });

  it("getActiveVaultsPaginated invokes get_active_vaults_paginated with u32 offset and limit", () => {
    const { method, args } = invoked(client.getActiveVaultsPaginated(5, 20));
    expect(method).toBe("get_active_vaults_paginated");
    expect(args).toEqual([5, 20]);
  });

  it("aggregatorVault invokes aggregator_vault without arguments", () => {
    expect(invoked(client.aggregatorVault())).toEqual({ method: "aggregator_vault", args: [] });
  });

  it("transferAdmin invokes transfer_admin with caller and new admin", () => {
    const { method, args } = invoked(client.transferAdmin({ caller: ADDR, newAdmin: ADDR }));
    expect(method).toBe("transfer_admin");
    expect(args.map(String)).toEqual([ADDR, ADDR]);
  });

  it("setOperator invokes set_operator with caller, operator, and status", () => {
    const { method, args } = invoked(client.setOperator({
      caller: ADDR,
      operator: ADDR,
      status: true,
    }));
    expect(method).toBe("set_operator");
    expect([String(args[0]), String(args[1]), args[2]]).toEqual([ADDR, ADDR, true]);
  });

  it("setDefaults invokes set_defaults with all four addresses", () => {
    const { method, args } = invoked(client.setDefaults({
      caller: ADDR,
      asset: ADDR,
      zkmeVerifier: ADDR,
      cooperator: ADDR,
    }));
    expect(method).toBe("set_defaults");
    expect(args.map(String)).toEqual([ADDR, ADDR, ADDR, ADDR]);
  });

  it("setVaultWasmHash invokes set_vault_wasm_hash with caller and encoded bytes", () => {
    const { method, args } = invoked(client.setVaultWasmHash({ caller: ADDR, hash: WASM_HASH }));
    expect(method).toBe("set_vault_wasm_hash");
    expect(String(args[0])).toBe(ADDR);
    expect(Array.from(args[1] as Uint8Array)).toEqual(Array.from(Buffer.from(WASM_HASH, "hex")));
  });

  it("admin invokes admin without arguments", () => {
    expect(invoked(client.admin())).toEqual({ method: "admin", args: [] });
  });

  it("isOperator invokes is_operator with the account address", () => {
    const { method, args } = invoked(client.isOperator(ADDR));
    expect(method).toBe("is_operator");
    expect(args.map(String)).toEqual([ADDR]);
  });

  it("defaultAsset invokes default_asset without arguments", () => {
    expect(invoked(client.defaultAsset())).toEqual({ method: "default_asset", args: [] });
  });

  it("defaultZkmeVerifier invokes default_zkme_verifier without arguments", () => {
    expect(invoked(client.defaultZkmeVerifier())).toEqual({ method: "default_zkme_verifier", args: [] });
  });

  it("defaultCooperator invokes default_cooperator without arguments", () => {
    expect(invoked(client.defaultCooperator())).toEqual({ method: "default_cooperator", args: [] });
  });

  it("invoke forwards the method name and encoded arguments", () => {
    const { method, args } = invoked(client.invoke(
      "future_factory_method",
      nativeToScVal("custom argument"),
      nativeToScVal(42, { type: "u32" }),
    ));
    expect(method).toBe("future_factory_method");
    expect(args).toEqual(["custom argument", 42]);
  });

  it("createSingleRwaVaultBatch invokes create_single_rwa_vault_batch with caller and encoded params", () => {
    const { method, args } = invoked(client.createSingleRwaVaultBatch({
      caller: ADDR,
      params: BATCH_PARAMS,
    }));
    expect(method).toBe("create_single_rwa_vault_batch");
    expect(String(args[0])).toBe(ADDR);
    expectBatchVaultFields(args[1], BATCH_PARAMS);
  });

  it("getVaultBrief invokes get_vault_brief with the vault address", () => {
    const { method, args } = invoked(client.getVaultBrief(ADDR));
    expect(method).toBe("get_vault_brief");
    expect(args.map(String)).toEqual([ADDR]);
  });

  it("getFactoryAdminOverview invokes get_factory_admin_overview without arguments", () => {
    expect(invoked(client.getFactoryAdminOverview())).toEqual({
      method: "get_factory_admin_overview",
      args: [],
    });
  });

  it("getDefaultsSnapshot invokes get_defaults_snapshot without arguments", () => {
    expect(invoked(client.getDefaultsSnapshot())).toEqual({
      method: "get_defaults_snapshot",
      args: [],
    });
  });

  it("getRegistryStats invokes get_registry_stats without arguments", () => {
    expect(invoked(client.getRegistryStats())).toEqual({
      method: "get_registry_stats",
      args: [],
    });
  });
});

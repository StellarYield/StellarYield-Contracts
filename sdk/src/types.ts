/**
 * TypeScript mirrors of Soroban `contracttype` structs and enums in the Rust contracts.
 * Field names and types align with `single_rwa_vault::types` and `vault_factory::types`.
 */

/** `single_rwa_vault::VaultState` */
export type VaultState =
  | "Funding"
  | "Active"
  | "Matured"
  | "Closed"
  | "Cancelled";

/** `vault_factory::VaultType` */
export type VaultType = "SingleRwa" | "Aggregator";

/** `vault_factory::VaultStatus` */
export type VaultStatus = "Active" | "Inactive";

/** `vault_factory::Role` */
export type FactoryRole =
  | "YieldOperator"
  | "LifecycleManager"
  | "ComplianceOfficer"
  | "TreasuryManager"
  | "FullOperator";

/** `single_rwa_vault::InitParams` */
export interface InitParams {
  asset: string;
  share_name: string;
  share_symbol: string;
  share_decimals: number;
  admin: string;
  zkme_verifier: string;
  cooperator: string;
  funding_target: bigint;
  maturity_date: bigint;
  min_deposit: bigint;
  max_deposit_per_user: bigint;
  early_redemption_fee_bps: number;
  funding_deadline: bigint;
  rwa_name: string;
  rwa_symbol: string;
  rwa_document_uri: string;
  rwa_category: string;
  expected_apy: number;
}

/** `single_rwa_vault::RwaDetails` */
export interface RwaDetails {
  name: string;
  symbol: string;
  document_uri: string;
  category: string;
  expected_apy: number;
}

/** `single_rwa_vault::RedemptionRequest` */
export interface RedemptionRequest {
  user: string;
  shares: bigint;
  request_time: bigint;
  processed: boolean;
}

/** `vault_factory::VaultInfo` */
export interface VaultInfo {
  vault: string;
  asset: string;
  vault_type: VaultType;
  name: string;
  symbol: string;
  active: boolean;
  created_at: bigint;
}

/** `vault_factory::BatchVaultParams` / `CreateVaultParams` */
export interface BatchVaultParams {
  asset: string;
  name: string;
  symbol: string;
  rwa_name: string;
  rwa_symbol: string;
  rwa_document_uri: string;
  rwa_category: string;
  expected_apy: number;
  maturity_date: bigint;
  funding_deadline: bigint;
  funding_target: bigint;
  min_deposit: bigint;
  max_deposit_per_user: bigint;
  early_redemption_fee_bps: number;
}

export type CreateVaultParams = BatchVaultParams;

/** `vault_factory::SingleRwaVaultInitParams` (deploy constructor payload) */
export interface SingleRwaVaultInitParams {
  asset: string;
  share_name: string;
  share_symbol: string;
  share_decimals: number;
  admin: string;
  zkme_verifier: string;
  cooperator: string;
  funding_target: bigint;
  maturity_date: bigint;
  min_deposit: bigint;
  max_deposit_per_user: bigint;
  early_redemption_fee_bps: number;
  funding_deadline: bigint;
  rwa_name: string;
  rwa_symbol: string;
  rwa_document_uri: string;
  rwa_category: string;
  expected_apy: number;
}

/** `single_rwa_vault::VaultOverview` */
export interface VaultOverview {
  state: VaultState;
  paused: boolean;
  asset: string;
  total_assets: bigint;
  total_supply: bigint;
  current_epoch: number;
  maturity_date: bigint;
}

/** `single_rwa_vault::UserOverview` */
export interface UserOverview {
  share_balance: bigint;
  pending_yield: bigint;
  total_deposited: bigint;
  is_blacklisted: boolean;
  is_kyc_verified: boolean;
}

/** `single_rwa_vault::YieldReconciliation` */
export interface YieldReconciliation {
  total_yield_distributed: bigint;
  total_yield_claimed: bigint;
  total_yield_unclaimed: bigint;
  vault_asset_balance: bigint;
  total_principal_deposited: bigint;
  balance_discrepancy: bigint;
}

/** `single_rwa_vault::VaultHealth` */
export interface VaultHealth {
  state: VaultState;
  paused: boolean;
  total_supply: bigint;
  total_assets: bigint;
  share_price: bigint;
  current_epoch: number;
  time_to_maturity: bigint;
  funding_progress: bigint;
  investor_count: number;
}

/** `single_rwa_vault::EpochData` (one element of `get_epoch_range`). */
export interface EpochData {
  epoch: number;
  yield_amount: bigint;
  total_shares: bigint;
  yield_per_share: bigint;
  timestamp: bigint;
}

/** Result of `get_epoch_range`: `EpochData` for each epoch in the requested range. */
export type EpochRange = EpochData[];

/** `single_rwa_vault::EpochActivity` */
export interface EpochActivity {
  deposits_count: number;
  deposits_volume: bigint;
  withdrawals_count: number;
  withdrawals_volume: bigint;
  transfers_count: number;
  transfers_volume: bigint;
  redemptions_count: number;
  redemptions_volume: bigint;
}

/** `single_rwa_vault::EarlyRedemptionFeePreview` */
export interface EarlyRedemptionFeePreview {
  gross_assets: bigint;
  fee_amount: bigint;
  net_assets: bigint;
  fee_bps: number;
}

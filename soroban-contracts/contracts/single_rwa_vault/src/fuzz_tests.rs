
extern crate std;

use proptest::prelude::*;
use soroban_sdk::{contract, contractimpl, testutils::Address as _, Address, Env, String};

use crate::{InitParams, SingleRWAVault, SingleRWAVaultClient};

// ── Mock SEP-41 token ─────────────────────────────────────────────────────────

#[contract]
pub struct FuzzToken;

#[contractimpl]
impl FuzzToken {
    pub fn balance(e: Env, id: Address) -> i128 {
        e.storage().persistent().get(&id).unwrap_or(0i128)
    }

    pub fn transfer(e: Env, from: Address, to: Address, amount: i128) {
        from.require_auth();

        let from_bal: i128 = e.storage().persistent().get(&from).unwrap_or(0);
        assert!(from_bal >= amount, "insufficient balance");

        e.storage().persistent().set(&from, &(from_bal - amount));

        let to_bal: i128 = e.storage().persistent().get(&to).unwrap_or(0);
        e.storage().persistent().set(&to, &(to_bal + amount));
    }

    pub fn mint(e: Env, to: Address, amount: i128) {
        let bal: i128 = e.storage().persistent().get(&to).unwrap_or(0);
        e.storage().persistent().set(&to, &(bal + amount));
    }
}

// ── Mock zkMe verifier ────────────────────────────────────────────────────────

#[contract]
pub struct FuzzZkme;

#[contractimpl]
impl FuzzZkme {
    pub fn has_approved(_e: Env, _cooperator: Address, _user: Address) -> bool {
        true
    }
}

// ── Test helpers ──────────────────────────────────────────────────────────────

struct TestCtx {
    env: Env,
    vault_id: Address,
    token_id: Address,
    admin: Address,
}

fn setup() -> TestCtx {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let cooperator = Address::generate(&env);
    let token_id = env.register(FuzzToken, ());
    let zkme_id = env.register(FuzzZkme, ());

    let vault_id = env.register(
        SingleRWAVault,
        (InitParams {
            max_investors: 0,
            asset: token_id.clone(),
            share_name: String::from_str(&env, "Fuzz Share"),
            share_symbol: String::from_str(&env, "FZ"),
            share_decimals: 6,
            admin: admin.clone(),
            zkme_verifier: zkme_id,
            cooperator,
            funding_target: 0,
            maturity_date: 9_999_999_999,
            funding_deadline: 0,
            min_deposit: 1,
            max_deposit_per_user: 0,
            early_redemption_fee_bps: 200,
            operator_fee_bps: 0,
            rwa_name: String::from_str(&env, "Fuzz RWA"),
            rwa_symbol: String::from_str(&env, "FRWA"),
            rwa_document_uri: String::from_str(&env, "https://example.com"),
            rwa_category: String::from_str(&env, "Bond"),
            expected_apy: 500,
            timelock_delay: 172800,
            yield_vesting_period: 0,
            lock_up_period: 0,
        },),
    );

    TestCtx {
        env,
        vault_id,
        token_id,
        admin,
    }
}

fn mint_and_deposit(ctx: &TestCtx, user: &Address, amount: i128) -> i128 {
    FuzzTokenClient::new(&ctx.env, &ctx.token_id).mint(user, &amount);
    SingleRWAVaultClient::new(&ctx.env, &ctx.vault_id).deposit(user, &amount, user)
}

fn activate(ctx: &TestCtx) {
    SingleRWAVaultClient::new(&ctx.env, &ctx.vault_id).activate_vault(&ctx.admin);
}

// ── Property 1: Yield conservation ────────────────────────────────────────────

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    #[ignore]
    fn fuzz_yield_conservation(
        deposit_a in 1_000i128..10_000_000i128,
        deposit_b in 1_000i128..10_000_000i128,
        yield_amount in 1_000i128..5_000_000i128,
    ) {
        let ctx = setup();
        let vault = SingleRWAVaultClient::new(&ctx.env, &ctx.vault_id);

        let user_a = Address::generate(&ctx.env);
        let user_b = Address::generate(&ctx.env);

        mint_and_deposit(&ctx, &user_a, deposit_a);
        mint_and_deposit(&ctx, &user_b, deposit_b);
        activate(&ctx);

        FuzzTokenClient::new(&ctx.env, &ctx.token_id)
            .mint(&ctx.admin, &yield_amount);

        vault.distribute_yield(&ctx.admin, &yield_amount);

        let pending = vault.pending_yield(&user_a)
            + vault.pending_yield(&user_b);

        let claimed = vault.total_yield_claimed(&user_a)
            + vault.total_yield_claimed(&user_b);

        prop_assert!(
            pending + claimed <= vault.total_yield_distributed(),
            "yield conservation violated"
        );
    }
}

// ── Property 2: Share conservation ────────────────────────────────────────────

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    #[ignore]
    fn fuzz_share_conservation(
        deposit_a in 1_000i128..10_000_000i128,
        deposit_b in 1_000i128..10_000_000i128,
        deposit_c in 1_000i128..10_000_000i128,
    ) {
        let ctx = setup();
        let vault = SingleRWAVaultClient::new(&ctx.env, &ctx.vault_id);

        let users = [
            Address::generate(&ctx.env),
            Address::generate(&ctx.env),
            Address::generate(&ctx.env),
        ];

        for (user, amount) in users.iter().zip([deposit_a, deposit_b, deposit_c]) {
            mint_and_deposit(&ctx, user, amount);
        }

        let total = users.iter()
            .map(|user| vault.balance(user))
            .sum::<i128>();

        prop_assert_eq!(total, vault.total_supply());
    }
}

// ── Property 3: No double-claim ───────────────────────────────────────────────

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    #[ignore]
    fn fuzz_no_double_claim(
        deposit_amount in 1_000i128..10_000_000i128,
        yield_amount in 1_000i128..5_000_000i128,
    ) {
        let ctx = setup();
        let vault = SingleRWAVaultClient::new(&ctx.env, &ctx.vault_id);
        let user = Address::generate(&ctx.env);

        mint_and_deposit(&ctx, &user, deposit_amount);
        activate(&ctx);

        FuzzTokenClient::new(&ctx.env, &ctx.token_id)
            .mint(&ctx.admin, &yield_amount);

        vault.distribute_yield(&ctx.admin, &yield_amount);

        let first_claim = vault.claim_yield(&user);
        prop_assert!(first_claim > 0);

        prop_assert_eq!(vault.pending_yield(&user), 0);
    }
}

// ── Property 4: Deposit/redeem round-trip ─────────────────────────────────────

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    #[ignore]
    fn fuzz_deposit_redeem_roundtrip(
        amount in 1_000i128..10_000_000i128,
    ) {
        let ctx = setup();
        let vault = SingleRWAVaultClient::new(&ctx.env, &ctx.vault_id);
        let token = FuzzTokenClient::new(&ctx.env, &ctx.token_id);

        let user = Address::generate(&ctx.env);
        let shares = mint_and_deposit(&ctx, &user, amount);

        activate(&ctx);

        let balance_before = token.balance(&user);
        let assets_out = vault.redeem(&user, &shares, &user, &user);
        let balance_after = token.balance(&user);

        prop_assert!(
            (amount - assets_out).abs() <= 1,
            "round-trip deviation: deposited={}, received={}",
            amount, assets_out
        );

        prop_assert_eq!(balance_after - balance_before, assets_out);
    }
}

// ── Property 5: Yield monotonicity ────────────────────────────────────────────

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    #[ignore]
    fn fuzz_yield_monotonicity(
        deposit_amount in 10_000i128..10_000_000i128,
        yields in prop::array::uniform3(1_000i128..2_000_000i128),
    ) {
        let ctx = setup();
        let vault = SingleRWAVaultClient::new(&ctx.env, &ctx.vault_id);
        let user = Address::generate(&ctx.env);

        mint_and_deposit(&ctx, &user, deposit_amount);
        activate(&ctx);

        let mut previous = vault.total_yield_distributed();

        for amount in yields {
            FuzzTokenClient::new(&ctx.env, &ctx.token_id)
                .mint(&ctx.admin, &amount);

            vault.distribute_yield(&ctx.admin, &amount);

            let current = vault.total_yield_distributed();
            prop_assert!(current >= previous);
            previous = current;
        }
    }
}

// ── Property 6: Snapshot consistency ──────────────────────────────────────────

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    #[ignore]
    fn fuzz_snapshot_consistency_after_transfer(
        deposit_a in 10_000i128..10_000_000i128,
        deposit_b in 10_000i128..10_000_000i128,
        transfer_pct in 1u32..50u32,
        yield_amount in 1_000i128..5_000_000i128,
    ) {
        let ctx = setup();
        let vault = SingleRWAVaultClient::new(&ctx.env, &ctx.vault_id);

        let user_a = Address::generate(&ctx.env);
        let user_b = Address::generate(&ctx.env);

        mint_and_deposit(&ctx, &user_a, deposit_a);
        mint_and_deposit(&ctx, &user_b, deposit_b);
        activate(&ctx);

        let transfer_amount = vault.balance(&user_a)
            * transfer_pct as i128 / 100;

        if transfer_amount > 0 {
            vault.transfer(&user_a, &user_b, &transfer_amount);
        }

        FuzzTokenClient::new(&ctx.env, &ctx.token_id)
            .mint(&ctx.admin, &yield_amount);

        vault.distribute_yield(&ctx.admin, &yield_amount);

        prop_assert_eq!(
            vault.balance(&user_a) + vault.balance(&user_b),
            vault.total_supply()
        );

        prop_assert!(
            vault.pending_yield(&user_a) + vault.pending_yield(&user_b)
                <= vault.total_yield_distributed()
        );
    }
}

// ── Property 7: Balance sanity invariants ─────────────────────────────────────

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    #[ignore]
    fn fuzz_balance_sanity_invariants(
        deposit_a in 1_000i128..10_000_000i128,
        deposit_b in 1_000i128..10_000_000i128,
        transfer_pct in 0u32..=100u32,
    ) {
        let ctx = setup();
        let vault = SingleRWAVaultClient::new(&ctx.env, &ctx.vault_id);

        let user_a = Address::generate(&ctx.env);
        let user_b = Address::generate(&ctx.env);

        mint_and_deposit(&ctx, &user_a, deposit_a);
        mint_and_deposit(&ctx, &user_b, deposit_b);

        let transfer_amount = vault.balance(&user_a)
            .saturating_mul(transfer_pct as i128) / 100;

        if transfer_amount > 0 {
            vault.transfer(&user_a, &user_b, &transfer_amount);
        }

        let bal_a = vault.balance(&user_a);
        let bal_b = vault.balance(&user_b);
        let total = vault.total_supply();

        prop_assert!(bal_a >= 0 && bal_b >= 0 && total >= 0);
        prop_assert!(bal_a <= total && bal_b <= total);
        prop_assert_eq!(bal_a + bal_b, total);
        prop_assert!(bal_a.checked_add(bal_b).is_some());
    }
}

// ── Property 8: Preview round-trip consistency ────────────────────────────────

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    #[ignore]
    fn fuzz_preview_roundtrip_consistency(
        assets in 1_000i128..10_000_000i128,
    ) {
        let ctx = setup();
        let vault = SingleRWAVaultClient::new(&ctx.env, &ctx.vault_id);
        let user = Address::generate(&ctx.env);

        mint_and_deposit(&ctx, &user, assets);

        let shares = vault.preview_deposit(&assets);
        prop_assert!(shares >= 0);

        if shares > 0 {
            let assets_back = vault.preview_redeem(&shares);

            prop_assert!(assets_back <= assets);
            prop_assert!(assets - assets_back <= shares);
        }
    }
}

// ── Property 9: Conversion monotonicity ───────────────────────────────────────

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    #[ignore]
    fn fuzz_convert_monotonicity(
        small in 1_000i128..5_000_000i128,
        extra in 1i128..5_000_000i128,
    ) {
        let ctx = setup();
        let vault = SingleRWAVaultClient::new(&ctx.env, &ctx.vault_id);
        let user = Address::generate(&ctx.env);

        mint_and_deposit(&ctx, &user, small + extra);

        let large = small + extra;

        prop_assert!(
            vault.convert_to_shares(&large) >= vault.convert_to_shares(&small)
        );

        prop_assert!(
            vault.convert_to_assets(&large) >= vault.convert_to_assets(&small)
        );
    }
}

// ── Property 10: Max deposit/redeem bounds ────────────────────────────────────

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    #[ignore]
    fn fuzz_max_deposit_redeem_bounds(
        deposit_a in 1_000i128..10_000_000i128,
        deposit_b in 1_000i128..10_000_000i128,
    ) {
        let ctx = setup();
        let vault = SingleRWAVaultClient::new(&ctx.env, &ctx.vault_id);

        let user_a = Address::generate(&ctx.env);
        let user_b = Address::generate(&ctx.env);

        mint_and_deposit(&ctx, &user_a, deposit_a);
        mint_and_deposit(&ctx, &user_b, deposit_b);

        prop_assert!(vault.max_deposit(&user_a) >= 0);
        prop_assert!(vault.max_deposit(&user_b) >= 0);

        activate(&ctx);

        let total = vault.total_supply();
        let max_red_a = vault.max_redeem(&user_a);
        let max_red_b = vault.max_redeem(&user_b);

        prop_assert!(max_red_a >= 0 && max_red_b >= 0);
        prop_assert!(max_red_a <= total && max_red_b <= total);
        prop_assert!(max_red_a <= vault.balance(&user_a));
        prop_assert!(max_red_b <= vault.balance(&user_b));
    }
}

// ── Property 11: Total assets after yield ─────────────────────────────────────

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    #[ignore]
    fn fuzz_total_assets_gte_total_supply_after_yield(
        deposit_a in 1_000i128..10_000_000i128,
        deposit_b in 1_000i128..10_000_000i128,
        yield_amount in 0i128..5_000_000i128,
    ) {
        let ctx = setup();
        let vault = SingleRWAVaultClient::new(&ctx.env, &ctx.vault_id);

        let user_a = Address::generate(&ctx.env);
        let user_b = Address::generate(&ctx.env);

        mint_and_deposit(&ctx, &user_a, deposit_a);
        mint_and_deposit(&ctx, &user_b, deposit_b);
        activate(&ctx);

        if yield_amount > 0 {
            FuzzTokenClient::new(&ctx.env, &ctx.token_id)
                .mint(&ctx.admin, &yield_amount);

            vault.distribute_yield(&ctx.admin, &yield_amount);
        }

        let total_assets = vault.total_assets();
        let total_supply = vault.total_supply();

        prop_assert!(total_assets >= 0);
        prop_assert!(total_assets >= total_supply);
    }
}

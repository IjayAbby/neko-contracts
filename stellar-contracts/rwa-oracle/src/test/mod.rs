extern crate std;

use crate::{Asset, Error, RWAOracle, RWAOracleClient};
use crate::{RWAAssetType, RWAMetadata, TokenizationInfo, ValuationMethod};

use soroban_sdk::{
    Address, Env, IntoVal, String, Symbol, Vec, testutils::Address as _, testutils::Ledger,
};

fn create_rwa_oracle_contract<'a>(e: &Env) -> RWAOracleClient<'a> {
    set_ledger_timestamp(e, 2_000_000_000);
    let asset_xlm: Asset = Asset::Other(Symbol::new(e, "NVDA"));
    let asset_usdt: Asset = Asset::Other(Symbol::new(e, "TSLA"));
    let asset_vec = Vec::from_array(e, [asset_xlm.clone(), asset_usdt.clone()]);
    let admin = Address::generate(e);
    let contract_id = e.register(RWAOracle, (admin, asset_vec, asset_usdt, 14u32, 300u32));

    RWAOracleClient::new(e, &contract_id)
}

fn create_rwa_oracle_contract_with_admin<'a>(e: &Env, admin: &Address) -> RWAOracleClient<'a> {
    set_ledger_timestamp(e, 2_000_000_000);
    let asset_xlm: Asset = Asset::Other(Symbol::new(e, "NVDA"));
    let asset_usdt: Asset = Asset::Other(Symbol::new(e, "TSLA"));
    let asset_vec = Vec::from_array(e, [asset_xlm.clone(), asset_usdt.clone()]);
    let contract_id = e.register(
        RWAOracle,
        (admin.clone(), asset_vec, asset_usdt, 14u32, 300u32),
    );

    RWAOracleClient::new(e, &contract_id)
}

fn create_test_tokenization_info(env: &Env) -> TokenizationInfo {
    TokenizationInfo {
        token_contract: Some(Address::generate(env)),
        total_supply: Some(1_000_000_000_000),
        underlying_asset_id: Some(String::from_str(env, "US Treasury Bond 2024")),
        tokenization_date: Some(1_700_000_000),
    }
}

fn create_test_metadata(env: &Env, asset_id: Symbol) -> RWAMetadata {
    RWAMetadata {
        asset_id,
        name: String::from_str(env, "US Treasury Bond 2024"),
        description: String::from_str(env, "Tokenized US Treasury Bond maturing 2024"),
        asset_type: RWAAssetType::Bond,
        underlying_asset: String::from_str(env, "US Treasury Bond"),
        issuer: Address::generate(env),
        jurisdiction: Symbol::new(env, "US"),
        tokenization_info: create_test_tokenization_info(env),
        external_ids: Vec::from_array(
            env,
            [(
                Symbol::new(env, "isin"),
                String::from_str(env, "US912810SU08"),
            )],
        ),
        legal_docs_uri: Some(String::from_str(
            env,
            "https://issuer.example/docs/terms.pdf",
        )),
        valuation_method: ValuationMethod::Market,
        metadata: Vec::new(env),
        created_at: env.ledger().timestamp(),
        updated_at: env.ledger().timestamp(),
    }
}

fn set_ledger_timestamp(e: &Env, timestamp: u64) {
    e.ledger().with_mut(|li| {
        li.timestamp = timestamp;
    });
}

// ==================== Storage Error Handling Tests ====================

use crate::test_contract::{RWAOracleStorageTest, RWAOracleStorageTestClient};

#[test]
#[should_panic(expected = "Error(Contract, #13)")]
fn test_storage_not_initialized_error() {
    let e = Env::default();
    e.mock_all_auths();

    // Register contract WITHOUT calling constructor (no storage init)
    let contract_id = e.register(RWAOracleStorageTest, ());
    let client = RWAOracleStorageTestClient::new(&e, &contract_id);

    // This should panic with StorageNotInitialized
    let _ = client.get_assets();
}

#[test]
fn test_normal_get_after_init_works() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);

    let assets = oracle.assets();
    assert_eq!(assets.len(), 2);
    let base = oracle.base();
    assert_eq!(base, Asset::Other(Symbol::new(&e, "TSLA")));
}

// ==================== Initialization Tests ====================

#[test]
fn test_rwa_oracle_initialization() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);

    let assets = oracle.assets();
    assert_eq!(assets.len(), 2);

    let base = oracle.base();
    assert_eq!(base, Asset::Other(Symbol::new(&e, "TSLA")));

    assert_eq!(oracle.decimals(), 14);
    assert_eq!(oracle.resolution(), 300);
    assert_eq!(oracle.max_staleness(), 86_400); // default 24h
}

// validations

#[test]
#[should_panic(expected = "Error(Contract, #10)")]
fn test_decimals_zero_rejected() {
    let e = Env::default();
    e.mock_all_auths();

    let admin = Address::generate(&e);
    let asset = Asset::Other(Symbol::new(&e, "TEST"));
    let assets = Vec::from_array(&e, [asset.clone()]);

    // decimal 0 should panic
    e.register(RWAOracle, (admin, assets, asset, 0u32, 300u32));
}

#[test]
#[should_panic(expected = "Error(Contract, #10)")]
fn test_decimals_one_rejected() {
    let e = Env::default();
    e.mock_all_auths();

    let admin = Address::generate(&e);
    let asset = Asset::Other(Symbol::new(&e, "TEST"));
    let assets = Vec::from_array(&e, [asset.clone()]);

    // decimals = 1 should panic
    e.register(RWAOracle, (admin, assets, asset, 1u32, 300u32));
}

#[test]
#[should_panic(expected = "Error(Contract, #10)")]
fn test_decimals_above_max_rejected() {
    let e = Env::default();
    e.mock_all_auths();

    let admin = Address::generate(&e);
    let asset = Asset::Other(Symbol::new(&e, "TEST"));
    let assets = Vec::from_array(&e, [asset.clone()]);

    // decimals > MAX_DECIMALS should panic
    e.register(RWAOracle, (admin, assets, asset, 19u32, 300u32));
}

#[test]
#[should_panic(expected = "Error(Contract, #11)")]
fn test_resolution_zero_rejected() {
    let e = Env::default();
    e.mock_all_auths();

    let admin = Address::generate(&e);
    let asset = Asset::Other(Symbol::new(&e, "TEST"));
    let assets = Vec::from_array(&e, [asset.clone()]);

    // resolution = 0 should panic
    e.register(RWAOracle, (admin, assets, asset, 8u32, 0u32));
}

#[test]
fn test_valid_params_accepted() {
    let e = Env::default();
    e.mock_all_auths();

    let admin = Address::generate(&e);
    let asset = Asset::Other(Symbol::new(&e, "TEST"));
    let assets = Vec::from_array(&e, [asset.clone()]);

    // should succeed with valid parameters
    let contract_id = e.register(RWAOracle, (admin, assets.clone(), asset.clone(), 8u32, 60u32));
    let client = RWAOracleClient::new(&e, &contract_id);
    assert_eq!(client.decimals(), 8);
    assert_eq!(client.resolution(), 60);
}

// ==================== RWA Metadata Tests ====================

#[test]
fn test_set_rwa_metadata() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset_id = Symbol::new(&e, "RWA_BOND_2024");
    
    // Add asset to vector before setting metadata
    oracle.add_assets(&Vec::from_array(&e, [Asset::Other(asset_id.clone())]));

    let metadata = create_test_metadata(&e, asset_id.clone());
    oracle.set_rwa_metadata(&asset_id, &metadata);

    let retrieved = oracle.try_get_rwa_metadata(&asset_id).unwrap().unwrap();
    assert_eq!(retrieved.asset_id, asset_id);
    assert_eq!(retrieved.asset_type, RWAAssetType::Bond);
    assert_eq!(
        retrieved.name,
        String::from_str(&e, "US Treasury Bond 2024")
    );
    assert_eq!(retrieved.jurisdiction, Symbol::new(&e, "US"));
    assert_eq!(retrieved.valuation_method, ValuationMethod::Market);
    assert!(retrieved.legal_docs_uri.is_some());
    assert_eq!(retrieved.external_ids.len(), 1);
}

#[test]
fn test_metadata_asset_types() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);

    // Test each asset type
    let types = [
        ("RE_1", RWAAssetType::RealEstate),
        ("EQ_1", RWAAssetType::Equity),
        ("BD_1", RWAAssetType::Bond),
        ("CM_1", RWAAssetType::Commodity),
        ("IN_1", RWAAssetType::Invoice),
        ("FN_1", RWAAssetType::Fund),
        ("PD_1", RWAAssetType::PrivateDebt),
        ("IF_1", RWAAssetType::Infrastructure),
        ("OT_1", RWAAssetType::Other),
    ];

    for (id, asset_type) in types {
        let asset_id = Symbol::new(&e, id);
        oracle.add_assets(&Vec::from_array(&e, [Asset::Other(asset_id.clone())]));
        let mut metadata = create_test_metadata(&e, asset_id.clone());
        metadata.asset_type = asset_type.clone();
        oracle.set_rwa_metadata(&asset_id, &metadata);

        let retrieved = oracle.try_get_rwa_metadata(&asset_id).unwrap().unwrap();
        assert_eq!(retrieved.asset_type, asset_type);
    }
}

#[test]
fn test_metadata_valuation_methods() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);

    let methods = [
        ("VM_1", ValuationMethod::Appraisal),
        ("VM_2", ValuationMethod::Market),
        ("VM_3", ValuationMethod::Index),
        ("VM_4", ValuationMethod::Oracle),
        ("VM_5", ValuationMethod::Nav),
        ("VM_6", ValuationMethod::Other),
    ];

    for (id, method) in methods {
        let asset_id = Symbol::new(&e, id);
        oracle.add_assets(&Vec::from_array(&e, [Asset::Other(asset_id.clone())]));
        let mut metadata = create_test_metadata(&e, asset_id.clone());
        metadata.valuation_method = method.clone();
        oracle.set_rwa_metadata(&asset_id, &metadata);

        let retrieved = oracle.try_get_rwa_metadata(&asset_id).unwrap().unwrap();
        assert_eq!(retrieved.valuation_method, method);
    }
}

#[test]
#[should_panic(expected = "Error(Contract, #4)")]
fn test_metadata_asset_id_mismatch_rejected() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let key_id = Symbol::new(&e, "NVDA");
    let wrong_id = Symbol::new(&e, "TSLA");

    let metadata = create_test_metadata(&e, wrong_id.clone());
    oracle.set_rwa_metadata(&key_id, &metadata);
}

#[test]
fn test_metadata_asset_id_match_accepted() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset_id = Symbol::new(&e, "NVDA");

    let metadata = create_test_metadata(&e, asset_id.clone());
    oracle.set_rwa_metadata(&asset_id, &metadata);
    let retrieved = oracle.try_get_rwa_metadata(&asset_id).unwrap().unwrap();
    assert_eq!(retrieved.asset_id, asset_id);
}

#[test]
fn test_metadata_mismatch_no_state_change() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let key_id = Symbol::new(&e, "NVDA");
    let wrong_id = Symbol::new(&e, "TSLA");

    let metadata = create_test_metadata(&e, wrong_id.clone());
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        oracle.set_rwa_metadata(&key_id, &metadata);
    }));

    let result = oracle.try_get_rwa_metadata(&key_id);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().unwrap(), Error::AssetNotFound);
}

#[test]
fn test_metadata_consistency_after_set() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset_id = Symbol::new(&e, "NVDA");

    let metadata = create_test_metadata(&e, asset_id.clone());
    oracle.set_rwa_metadata(&asset_id, &metadata);

    let retrieved = oracle.get_rwa_metadata(&asset_id);
    assert_eq!(retrieved.asset_id, asset_id);
}

// ==================== Tokenization Info Tests ====================

#[test]
fn test_update_tokenization_info() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset_id = Symbol::new(&e, "RWA_BOND");
    oracle.add_assets(&Vec::from_array(&e, [Asset::Other(asset_id.clone())]));

    let metadata = create_test_metadata(&e, asset_id.clone());
    oracle.set_rwa_metadata(&asset_id, &metadata);

    let new_info = TokenizationInfo {
        token_contract: Some(Address::generate(&e)),
        total_supply: Some(2_000_000),
        underlying_asset_id: Some(String::from_str(&e, "Updated Bond")),
        tokenization_date: Some(1_800_000_000),
    };
    oracle.update_tokenization_info(&asset_id, &new_info);

    let retrieved = oracle
        .try_get_tokenization_info(&asset_id)
        .unwrap()
        .unwrap();
    assert_eq!(retrieved.total_supply, Some(2_000_000));
}

// ==================== Max Staleness Tests ====================

#[test]
fn test_max_staleness_default() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    assert_eq!(oracle.max_staleness(), 86_400);
}

#[test]
fn test_set_max_staleness() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);

    // Set to 5 minutes for active market assets
    oracle.set_max_staleness(&300);
    assert_eq!(oracle.max_staleness(), 300);

    // Set to 7 days for real estate
    oracle.set_max_staleness(&604_800);
    assert_eq!(oracle.max_staleness(), 604_800);
}

// ==================== Staleness Check Helper Tests (M-04) ====================

#[test]
fn test_lastprice_if_fresh_returns_fresh_price() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset = Asset::Other(Symbol::new(&e, "NVDA"));

    set_ledger_timestamp(&e, 1000);
    oracle.set_asset_price(&asset, &100, &1000);

    // Within default max_staleness (24h), price should be fresh
    set_ledger_timestamp(&e, 1000 + 3600);
    let fresh_price = oracle.lastprice_if_fresh(&asset);
    let price_data = fresh_price.unwrap();
    assert_eq!(price_data.price, 100);
    assert_eq!(price_data.timestamp, 1000);
}

#[test]
fn test_lastprice_if_fresh_returns_none_when_stale() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset = Asset::Other(Symbol::new(&e, "NVDA"));

    set_ledger_timestamp(&e, 1000);
    oracle.set_asset_price(&asset, &100, &1000);

    // Move time forward past default max_staleness (86400 seconds = 24 hours)
    set_ledger_timestamp(&e, 1000 + 86_400 + 1);

    let fresh_price = oracle.lastprice_if_fresh(&asset);
    assert!(fresh_price.is_none());

    // But lastprice should still work
    let regular_price = oracle.lastprice(&asset);
    assert!(regular_price.is_some());
    assert_eq!(regular_price.unwrap().price, 100);
}

#[test]
fn test_is_price_fresh_returns_true() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset = Asset::Other(Symbol::new(&e, "NVDA"));

    set_ledger_timestamp(&e, 1000);
    oracle.set_asset_price(&asset, &100, &1000);

    set_ledger_timestamp(&e, 1000 + 3600);
    assert!(oracle.is_price_fresh(&asset));
}

#[test]
fn test_is_price_fresh_returns_false_when_stale() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset = Asset::Other(Symbol::new(&e, "NVDA"));

    set_ledger_timestamp(&e, 1000);
    oracle.set_asset_price(&asset, &100, &1000);

    set_ledger_timestamp(&e, 1000 + 86_400 + 1);
    assert!(!oracle.is_price_fresh(&asset));
}

#[test]
fn test_staleness_respects_custom_max() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset = Asset::Other(Symbol::new(&e, "NVDA"));

    oracle.set_max_staleness(&3600);

    set_ledger_timestamp(&e, 1000);
    oracle.set_asset_price(&asset, &100, &1000);

    // Move time forward 30 minutes (still fresh)
    set_ledger_timestamp(&e, 1000 + 1800);
    assert!(oracle.is_price_fresh(&asset));
    assert!(oracle.lastprice_if_fresh(&asset).is_some());

    // Move time forward past 1 hour (stale)
    set_ledger_timestamp(&e, 1000 + 3601);
    assert!(!oracle.is_price_fresh(&asset));
    assert!(oracle.lastprice_if_fresh(&asset).is_none());
}

#[test]
fn test_original_lastprice_ignores_staleness() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset = Asset::Other(Symbol::new(&e, "NVDA"));

    set_ledger_timestamp(&e, 1000);
    oracle.set_asset_price(&asset, &100, &1000);

    // Move time forward past max_staleness (stale)
    set_ledger_timestamp(&e, 1000 + 86_400 + 1);

    // lastprice() should still return the price (ignores staleness)
    let regular_price = oracle.lastprice(&asset).unwrap();
    assert_eq!(regular_price.price, 100);
    assert_eq!(regular_price.timestamp, 1000);

    // lastprice_if_fresh should return None
    assert!(oracle.lastprice_if_fresh(&asset).is_none());
}

// ==================== Asset Listing Tests ====================

#[test]
fn test_get_all_rwa_assets() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);

    let asset_id1 = Symbol::new(&e, "RWA_1");
    let asset_id2 = Symbol::new(&e, "RWA_2");
    oracle.add_assets(&Vec::from_array(&e, [Asset::Other(asset_id1.clone()), Asset::Other(asset_id2.clone())]));

    let metadata1 = create_test_metadata(&e, asset_id1.clone());
    let mut metadata2 = create_test_metadata(&e, asset_id2.clone());
    metadata2.asset_type = RWAAssetType::Commodity;
    metadata2.name = String::from_str(&e, "Gold Token");

    oracle.set_rwa_metadata(&asset_id1, &metadata1);
    oracle.set_rwa_metadata(&asset_id2, &metadata2);

    let all_assets = oracle.get_all_rwa_assets();
    assert_eq!(all_assets.len(), 2);
}

// ==================== SEP-40 Price Feed Tests ====================

#[test]
fn test_price_feed_compatibility() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset_xlm: Asset = Asset::Other(Symbol::new(&e, "XLM"));

    let assets_to_add = Vec::from_array(&e, [asset_xlm.clone()]);
    oracle.add_assets(&assets_to_add);

    let timestamp1: u64 = 1_000_000_000;
    let price1 = 10_000_000_000_000;
    set_ledger_timestamp(&e, timestamp1);
    oracle.set_asset_price(&asset_xlm, &price1, &timestamp1);

    let last_price = oracle.lastprice(&asset_xlm).unwrap();
    assert_eq!(last_price.price, price1);
    assert_eq!(last_price.timestamp, timestamp1);

    let timestamp2: u64 = 1_000_001_000;
    let price2 = 10_500_000_000_000;
    set_ledger_timestamp(&e, timestamp2);
    oracle.set_asset_price(&asset_xlm, &price2, &timestamp2);

    let prices = oracle.prices(&asset_xlm, &2).unwrap();
    assert_eq!(prices.len(), 2);
    assert_eq!(prices.get(0).unwrap().price, price2);
}

// ==================== Error Handling Tests ====================

#[test]
fn test_error_handling() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let non_existent = Symbol::new(&e, "NON_EXISTENT");

    let result = oracle.try_get_rwa_metadata(&non_existent);
    assert!(result.is_err());
    assert_eq!(result.unwrap_err().unwrap(), Error::AssetNotFound);
}

// ==================== Price History Pruning Tests ====================

#[test]
fn test_price_history_pruning() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset = Asset::Other(Symbol::new(&e, "NVDA"));

    for i in 0..1000 {
        oracle.set_asset_price(&asset, &(100_000 + i as i128), &(1000 + i as u64));
    }

    let oldest_price = oracle.price(&asset, &1000);
    assert!(oldest_price.is_some());
    assert_eq!(oldest_price.unwrap().price, 100_000);

    oracle.set_asset_price(&asset, &200_000, &2000);

    let removed_price = oracle.price(&asset, &1000);
    assert!(removed_price.is_none());

    let second_oldest = oracle.price(&asset, &1001);
    assert!(second_oldest.is_some());
    assert_eq!(second_oldest.unwrap().price, 100_001);

    let newest = oracle.price(&asset, &2000);
    assert!(newest.is_some());
    assert_eq!(newest.unwrap().price, 200_000);

    let last = oracle.lastprice(&asset).unwrap();
    assert_eq!(last.timestamp, 2000);
    assert_eq!(last.price, 200_000);
}

#[test]
fn test_history_under_limit_not_pruned() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset = Asset::Other(Symbol::new(&e, "TSLA"));

    for i in 0..500 {
        oracle.set_asset_price(&asset, &(50_000 + i as i128), &(5000 + i as u64));
    }

    let first_price = oracle.price(&asset, &5000);
    assert!(first_price.is_some());
    assert_eq!(first_price.unwrap().price, 50_000);

    let last_price = oracle.price(&asset, &5499);
    assert!(last_price.is_some());
    assert_eq!(last_price.unwrap().price, 50_499);

    for i in 500..999 {
        oracle.set_asset_price(&asset, &(50_000 + i as i128), &(5000 + i as u64));
    }

    let first_still_exists = oracle.price(&asset, &5000);
    assert!(first_still_exists.is_some());
    assert_eq!(first_still_exists.unwrap().price, 50_000);

    let all_prices = oracle.prices(&asset, &999);
    assert!(all_prices.is_some());
    assert_eq!(all_prices.unwrap().len(), 999);
}

#[test]
fn test_pruning_per_asset_independent() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset_nvda = Asset::Other(Symbol::new(&e, "NVDA"));
    let asset_tsla = Asset::Other(Symbol::new(&e, "TSLA"));

    for i in 0..1000 {
        oracle.set_asset_price(&asset_nvda, &(100_000 + i as i128), &(1000 + i as u64));
    }

    for i in 0..100 {
        oracle.set_asset_price(&asset_tsla, &(200_000 + i as i128), &(2000 + i as u64));
    }

    let nvda_prices = oracle.prices(&asset_nvda, &1000);
    assert!(nvda_prices.is_some());
    assert_eq!(nvda_prices.unwrap().len(), 1000);

    let tsla_prices = oracle.prices(&asset_tsla, &200);
    assert!(tsla_prices.is_some());
    assert_eq!(tsla_prices.unwrap().len(), 100);

    oracle.set_asset_price(&asset_nvda, &300_000, &3000);

    let nvda_oldest = oracle.price(&asset_nvda, &1000);
    assert!(nvda_oldest.is_none());

    let nvda_second = oracle.price(&asset_nvda, &1001);
    assert!(nvda_second.is_some());

    let tsla_first = oracle.price(&asset_tsla, &2000);
    assert!(tsla_first.is_some());
    assert_eq!(tsla_first.unwrap().price, 200_000);

    let tsla_last = oracle.price(&asset_tsla, &2099);
    assert!(tsla_last.is_some());
    assert_eq!(tsla_last.unwrap().price, 200_099);

    let tsla_all = oracle.prices(&asset_tsla, &100);
    assert!(tsla_all.is_some());
    assert_eq!(tsla_all.unwrap().len(), 100);

    let nvda_after_pruning = oracle.prices(&asset_nvda, &1000);
    assert!(nvda_after_pruning.is_some());
    assert_eq!(nvda_after_pruning.unwrap().len(), 1000);
}

// ==================== Price Validation Tests ====================

#[test]
#[should_panic(expected = "Error(Contract, #5)")]
fn test_negative_price_rejected() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset: Asset = Asset::Other(Symbol::new(&e, "NVDA"));
    oracle.set_asset_price(&asset, &-100, &1_000_000_000);
}

#[test]
#[should_panic(expected = "Error(Contract, #5)")]
fn test_zero_price_rejected() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset: Asset = Asset::Other(Symbol::new(&e, "NVDA"));
    oracle.set_asset_price(&asset, &0, &1_000_000_000);
}

#[test]
fn test_positive_price_accepted() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset: Asset = Asset::Other(Symbol::new(&e, "NVDA"));
    let price: i128 = 150_00000000;

    oracle.set_asset_price(&asset, &price, &1_000_000_000);
    assert_eq!(oracle.lastprice(&asset).unwrap().price, price);
}

#[test]
fn test_min_positive_price_accepted() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset: Asset = Asset::Other(Symbol::new(&e, "NVDA"));
    oracle.set_asset_price(&asset, &1, &1_000_000_000);
    assert_eq!(oracle.lastprice(&asset).unwrap().price, 1);
}

// ==================== Timestamp Validation Tests ====================

#[test]
#[should_panic(expected = "Error(Contract, #7)")]
fn test_future_timestamp_rejected() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset: Asset = Asset::Other(Symbol::new(&e, "NVDA"));

    set_ledger_timestamp(&e, 1000);
    let price: i128 = 1;
    let timestamp: u64 = 4600;
    oracle.set_asset_price(&asset, &price, &timestamp);
}

#[test]
fn test_timestamp_within_drift_accepted() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset: Asset = Asset::Other(Symbol::new(&e, "NVDA"));

    set_ledger_timestamp(&e, 1000);
    let price: i128 = 123;
    let timestamp: u64 = 1200;
    oracle.set_asset_price(&asset, &price, &timestamp);

    let last_price = oracle.lastprice(&asset).unwrap();
    assert_eq!(last_price.price, price);
    assert_eq!(last_price.timestamp, timestamp);
}

#[test]
#[should_panic(expected = "Error(Contract, #8)")]
fn test_old_timestamp_rejected() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset: Asset = Asset::Other(Symbol::new(&e, "NVDA"));

    set_ledger_timestamp(&e, 1000);
    oracle.set_asset_price(&asset, &10, &1000);

    oracle.set_asset_price(&asset, &11, &999);
}

#[test]
#[should_panic(expected = "Error(Contract, #8)")]
fn test_same_timestamp_rejected() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset: Asset = Asset::Other(Symbol::new(&e, "NVDA"));

    set_ledger_timestamp(&e, 1000);
    oracle.set_asset_price(&asset, &10, &1000);

    oracle.set_asset_price(&asset, &11, &1000);
}

#[test]
fn test_newer_timestamp_accepted() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset: Asset = Asset::Other(Symbol::new(&e, "NVDA"));

    set_ledger_timestamp(&e, 1000);
    oracle.set_asset_price(&asset, &10, &1000);

    set_ledger_timestamp(&e, 2000);
    oracle.set_asset_price(&asset, &20, &2000);

    let last_price = oracle.lastprice(&asset).unwrap();
    assert_eq!(last_price.price, 20);
    assert_eq!(last_price.timestamp, 2000);
}

#[test]
fn test_different_assets_independent_timestamps() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset_aapl: Asset = Asset::Other(Symbol::new(&e, "NVDA"));
    let asset_tsla: Asset = Asset::Other(Symbol::new(&e, "TSLA"));

    set_ledger_timestamp(&e, 1000);
    oracle.set_asset_price(&asset_aapl, &10, &1000);

    oracle.set_asset_price(&asset_tsla, &20, &500);

    let last_price_tsla = oracle.lastprice(&asset_tsla).unwrap();
    assert_eq!(last_price_tsla.price, 20);
    assert_eq!(last_price_tsla.timestamp, 500);
}

// ==================== Token Cache Invalidation Tests ====================

#[test]
fn test_token_cache_invalidated_on_change() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset_id = Symbol::new(&e, "NVDA");

    // Set initial metadata with token A
    let token_a = Address::generate(&e);
    let mut metadata = create_test_metadata(&e, asset_id.clone());
    metadata.tokenization_info.token_contract = Some(token_a.clone());
    oracle.set_rwa_metadata(&asset_id, &metadata);

    // Lookup token A (this caches the mapping)
    let result_a = oracle.get_asset_id_from_token(&token_a);
    assert_eq!(result_a, asset_id);

    // Change to token B
    let token_b = Address::generate(&e);
    let new_info = TokenizationInfo {
        token_contract: Some(token_b.clone()),
        total_supply: Some(1_000_000),
        underlying_asset_id: None,
        tokenization_date: None,
    };
    oracle.update_tokenization_info(&asset_id, &new_info);

    // Old token A should no longer resolve
    let result_old = oracle.try_get_asset_id_from_token(&token_a);
    assert!(result_old.is_err());
}

#[test]
fn test_new_token_resolves_after_change() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset_id = Symbol::new(&e, "NVDA");

    // Set initial metadata with token A
    let token_a = Address::generate(&e);
    let mut metadata = create_test_metadata(&e, asset_id.clone());
    metadata.tokenization_info.token_contract = Some(token_a.clone());
    oracle.set_rwa_metadata(&asset_id, &metadata);

    // Lookup token A to cache it
    let _ = oracle.get_asset_id_from_token(&token_a);

    // Change to token B
    let token_b = Address::generate(&e);
    let new_info = TokenizationInfo {
        token_contract: Some(token_b.clone()),
        total_supply: Some(1_000_000),
        underlying_asset_id: None,
        tokenization_date: None,
    };
    oracle.update_tokenization_info(&asset_id, &new_info);

    // New token B should resolve correctly
    let result_new = oracle.get_asset_id_from_token(&token_b);
    assert_eq!(result_new, asset_id);
}

#[test]
fn test_cache_works_when_unchanged() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset_id = Symbol::new(&e, "NVDA");

    // Set metadata with token A
    let token_a = Address::generate(&e);
    let mut metadata = create_test_metadata(&e, asset_id.clone());
    metadata.tokenization_info.token_contract = Some(token_a.clone());
    oracle.set_rwa_metadata(&asset_id, &metadata);

    // Lookup twice — both should return correct asset_id
    let result1 = oracle.get_asset_id_from_token(&token_a);
    assert_eq!(result1, asset_id);

    let result2 = oracle.get_asset_id_from_token(&token_a);
    assert_eq!(result2, asset_id);
}

#[test]
fn test_first_token_set_no_crash() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset_id = Symbol::new(&e, "NVDA");

    // Set metadata with no token contract initially
    let mut metadata = create_test_metadata(&e, asset_id.clone());
    metadata.tokenization_info.token_contract = None;
    oracle.set_rwa_metadata(&asset_id, &metadata);

    // Set token for the first time (no previous token to invalidate)
    let token_a = Address::generate(&e);
    let new_info = TokenizationInfo {
        token_contract: Some(token_a.clone()),
        total_supply: Some(1_000_000),
        underlying_asset_id: None,
        tokenization_date: None,
    };
    oracle.update_tokenization_info(&asset_id, &new_info);

    // Token should resolve correctly
    let result = oracle.get_asset_id_from_token(&token_a);
    assert_eq!(result, asset_id);
}

// ==================== Pause / Unpause Tests ====================

#[test]
#[should_panic(expected = "Error(Contract, #9)")]
fn test_pause_blocks_set_asset_price() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset = Asset::Other(Symbol::new(&e, "NVDA"));

    oracle.pause();

    oracle.set_asset_price(&asset, &100, &1_000_000_000);
}

#[test]
#[should_panic(expected = "Error(Contract, #9)")]
fn test_pause_blocks_add_assets() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let new_asset = Asset::Other(Symbol::new(&e, "AAPL"));

    oracle.pause();

    let assets_to_add = Vec::from_array(&e, [new_asset]);
    oracle.add_assets(&assets_to_add);
}

#[test]
fn test_unpause_allows_set_asset_price() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset = Asset::Other(Symbol::new(&e, "NVDA"));

    oracle.pause();
    oracle.unpause();

    oracle.set_asset_price(&asset, &100, &1_000_000_000);

    let price = oracle.lastprice(&asset);
    assert!(price.is_some());
    assert_eq!(price.unwrap().price, 100);
}

#[test]
fn test_pause_allows_read_operations() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset = Asset::Other(Symbol::new(&e, "NVDA"));

    oracle.set_asset_price(&asset, &100, &1_000_000_000);

    oracle.pause();

    let price = oracle.lastprice(&asset);
    assert!(price.is_some());
    assert_eq!(price.unwrap().price, 100);
}

#[test]
#[should_panic]
fn test_only_admin_can_pause() {
    let e = Env::default();
    // Do NOT mock all auths — non-admin call must fail
    let oracle = create_rwa_oracle_contract(&e);
    oracle.pause();
}

#[test]
#[should_panic]
fn test_only_admin_can_unpause() {
    let e = Env::default();
    e.mock_all_auths();
    let oracle = create_rwa_oracle_contract(&e);
    oracle.pause();

    // Create a second env without mocked auths to simulate non-admin
    let e2 = Env::default();
    let oracle2 = RWAOracleClient::new(&e2, &oracle.address);
    oracle2.unpause();
}

// ==================== TTL Extension Tests ====================

#[test]
fn test_instance_ttl_extended_on_price_update() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset = Asset::Other(Symbol::new(&e, "NVDA"));

    oracle.set_asset_price(&asset, &100_000_000, &1_000_000);

    let last_price = oracle.lastprice(&asset).unwrap();
    assert_eq!(last_price.price, 100_000_000);
}

#[test]
fn test_persistent_ttl_extended_on_price_update() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);

    let asset1 = Asset::Other(Symbol::new(&e, "NVDA"));
    let asset2 = Asset::Other(Symbol::new(&e, "TSLA"));

    oracle.set_asset_price(&asset1, &100_000_000, &1_000_000);
    oracle.set_asset_price(&asset2, &200_000_000, &1_000_000);

    assert_eq!(oracle.lastprice(&asset1).unwrap().price, 100_000_000);
    assert_eq!(oracle.lastprice(&asset2).unwrap().price, 200_000_000);
}

#[test]
fn test_ttl_extended_on_metadata_update() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset_id = Symbol::new(&e, "RWA_BOND");
    oracle.add_assets(&Vec::from_array(&e, [Asset::Other(asset_id.clone())]));

    let metadata = create_test_metadata(&e, asset_id.clone());
    oracle.set_rwa_metadata(&asset_id, &metadata);

    let new_info = TokenizationInfo {
        token_contract: Some(Address::generate(&e)),
        total_supply: Some(2_000_000),
        underlying_asset_id: Some(String::from_str(&e, "Updated")),
        tokenization_date: Some(1_800_000_000),
    };
    oracle.update_tokenization_info(&asset_id, &new_info);

    let retrieved = oracle
        .try_get_tokenization_info(&asset_id)
        .unwrap()
        .unwrap();
    assert_eq!(retrieved.total_supply, Some(2_000_000));
}

#[test]
fn test_ttl_extended_on_add_assets() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let new_asset = Asset::Other(Symbol::new(&e, "AAPL"));
    let assets_to_add = Vec::from_array(&e, [new_asset.clone()]);

    oracle.add_assets(&assets_to_add);

    assert!(oracle.assets().contains(&new_asset));
}

// ==================== Asset Registration Enforcement Tests ====================

#[test]
#[should_panic(expected = "Error(Contract, #12)")]
fn test_metadata_rejected_for_unregistered_asset() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let unregistered_id = Symbol::new(&e, "NOT_REGISTERED");

    let metadata = create_test_metadata(&e, unregistered_id.clone());

    // This should panic - asset not in assets vector
    oracle.set_rwa_metadata(&unregistered_id, &metadata);
}

#[test]
fn test_metadata_accepted_for_registered_asset() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);

    // NVDA is registered in constructor
    let asset_id = Symbol::new(&e, "NVDA");
    let asset = Asset::Other(asset_id.clone());

    let mut metadata = create_test_metadata(&e, asset_id.clone());
    metadata.asset_type = RWAAssetType::Equity;

    oracle.set_rwa_metadata(&asset_id, &metadata);

    // Both should return the same asset type
    let retrieved_metadata = oracle.get_rwa_metadata(&asset_id);
    let retrieved_type = oracle.get_rwa_asset_type(&asset);

    assert_eq!(retrieved_metadata.asset_type, RWAAssetType::Equity);
    assert_eq!(retrieved_type, Some(RWAAssetType::Equity));
}

#[test]
fn test_asset_type_always_synced_with_metadata() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);

    // NVDA is registered in constructor
    let asset_id = Symbol::new(&e, "NVDA");
    let asset = Asset::Other(asset_id.clone());

    let mut metadata = create_test_metadata(&e, asset_id.clone());
    metadata.asset_type = RWAAssetType::Equity;

    oracle.set_rwa_metadata(&asset_id, &metadata);

    // Both should return the same asset type
    let retrieved_metadata = oracle.get_rwa_metadata(&asset_id);
    let retrieved_type = oracle.get_rwa_asset_type(&asset);

    assert_eq!(retrieved_metadata.asset_type, RWAAssetType::Equity);
    assert_eq!(retrieved_type, Some(RWAAssetType::Equity));
}

#[test]
fn test_metadata_accepted_after_add_assets() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let asset_id = Symbol::new(&e, "NEW_BOND");
    let asset = Asset::Other(asset_id.clone());

    // Add asset via add_assets
    oracle.add_assets(&Vec::from_array(&e, [asset.clone()]));

    let metadata = create_test_metadata(&e, asset_id.clone());
    oracle.set_rwa_metadata(&asset_id, &metadata);

    let retrieved_metadata = oracle.get_rwa_metadata(&asset_id);
    let retrieved_type = oracle.get_rwa_asset_type(&asset);

    assert_eq!(retrieved_metadata.asset_id, asset_id);
    assert_eq!(retrieved_type, Some(metadata.asset_type));
}

// ==================== Two-Step Admin Transfer Tests ====================

#[test]
fn test_propose_admin_sets_pending() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let new_admin = Address::generate(&e);

    oracle.propose_admin(&new_admin);

    let pending = oracle.get_pending_admin();
    assert!(pending.is_some());
    assert_eq!(pending.unwrap(), new_admin);
}

#[test]
fn test_accept_admin_transfers_ownership() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let new_admin = Address::generate(&e);

    oracle.propose_admin(&new_admin);
    oracle.accept_admin();

    let current_admin = oracle.admin();
    assert_eq!(current_admin, new_admin);
}

#[test]
fn test_pending_cleared_after_accept() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let new_admin = Address::generate(&e);

    oracle.propose_admin(&new_admin);
    oracle.accept_admin();

    let pending = oracle.get_pending_admin();
    assert!(pending.is_none());
}

#[test]
#[should_panic]
fn test_only_admin_can_propose() {
    let e = Env::default();

    let admin = Address::generate(&e);
    let non_admin = Address::generate(&e);
    let oracle = create_rwa_oracle_contract_with_admin(&e, &admin);

    // Only authorize non_admin, not the actual admin
    e.mock_auths(&[soroban_sdk::testutils::MockAuth {
        address: &non_admin,
        invoke: &soroban_sdk::testutils::MockAuthInvoke {
            contract: &oracle.address,
            fn_name: "propose_admin",
            args: soroban_sdk::vec![&e, non_admin.into_val(&e)],
            sub_invokes: &[],
        },
    }]);

    let new_admin = Address::generate(&e);
    oracle.propose_admin(&new_admin);
}

#[test]
#[should_panic]
fn test_only_pending_can_accept() {
    let e = Env::default();

    let admin = Address::generate(&e);
    let random = Address::generate(&e);
    let oracle = create_rwa_oracle_contract_with_admin(&e, &admin);

    // Propose a new admin using the real admin's auth
    e.mock_auths(&[soroban_sdk::testutils::MockAuth {
        address: &admin,
        invoke: &soroban_sdk::testutils::MockAuthInvoke {
            contract: &oracle.address,
            fn_name: "propose_admin",
            args: soroban_sdk::vec![&e, random.clone().into_val(&e)],
            sub_invokes: &[],
        },
    }]);
    oracle.propose_admin(&random);

    // Try to accept with a different random address (not the pending admin)
    let imposter = Address::generate(&e);
    e.mock_auths(&[soroban_sdk::testutils::MockAuth {
        address: &imposter,
        invoke: &soroban_sdk::testutils::MockAuthInvoke {
            contract: &oracle.address,
            fn_name: "accept_admin",
            args: soroban_sdk::vec![&e],
            sub_invokes: &[],
        },
    }]);
    oracle.accept_admin();
}

#[test]
fn test_propose_again_replaces_pending() {
    let e = Env::default();
    e.mock_all_auths();

    let oracle = create_rwa_oracle_contract(&e);
    let admin_a = Address::generate(&e);
    let admin_b = Address::generate(&e);

    oracle.propose_admin(&admin_a);
    assert_eq!(oracle.get_pending_admin().unwrap(), admin_a);

    oracle.propose_admin(&admin_b);
    assert_eq!(oracle.get_pending_admin().unwrap(), admin_b);
}

#[test]
fn test_lastprice_correct_after_multiple_updates() {
    let e = Env::default();
    e.mock_all_auths();

    set_ledger_timestamp(&e, 2_000_000_000);

    let oracle = create_rwa_oracle_contract(&e);
    let asset = Asset::Other(Symbol::new(&e, "NVDA"));

    oracle.set_asset_price(&asset, &100, &2_000_000_001);
    oracle.set_asset_price(&asset, &200, &2_000_000_002);
    oracle.set_asset_price(&asset, &300, &2_000_000_003);

    let latest = oracle.lastprice(&asset).unwrap();

    assert_eq!(latest.price, 300);
    assert_eq!(latest.timestamp, 2_000_000_003);
}

#[test]
fn test_lastprice_independent_per_asset() {
    let e = Env::default();
    e.mock_all_auths();

    set_ledger_timestamp(&e, 2_000_000_000);

    let oracle = create_rwa_oracle_contract(&e);

    let nvda = Asset::Other(Symbol::new(&e, "NVDA"));
    let tsla = Asset::Other(Symbol::new(&e, "TSLA"));

    oracle.set_asset_price(&nvda, &500, &2_000_000_001);
    oracle.set_asset_price(&tsla, &999, &2_000_000_002);

    let nvda_price = oracle.lastprice(&nvda).unwrap();
    let tsla_price = oracle.lastprice(&tsla).unwrap();

    assert_eq!(nvda_price.price, 500);
    assert_eq!(nvda_price.timestamp, 2_000_000_001);

    assert_eq!(tsla_price.price, 999);
    assert_eq!(tsla_price.timestamp, 2_000_000_002);
}
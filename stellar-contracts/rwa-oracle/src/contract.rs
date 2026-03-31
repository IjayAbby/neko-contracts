use soroban_sdk::{
    Address, BytesN, Env, Map, Symbol, Vec,
};

use crate::admin::Admin;
use crate::common::error::Error;
use crate::common::storage::RWAOracleStorage;
use crate::common::types::{
    DataKey, MAX_DECIMALS, MAX_PRICE_HISTORY, MAX_TIMESTAMP_DRIFT_SECONDS, MIN_DECIMALS,
    MIN_RESOLUTION, PERSISTENT_BUMP_AMOUNT, PERSISTENT_LIFETIME_THRESHOLD,
};
use crate::rwa::types::{RWAAssetType, RWAMetadata, TokenizationInfo};
use crate::sep40::{IsSep40, IsSep40Admin};
use crate::{Asset, PriceData};

#[contract]
pub struct RWAOracle;

#[contractimpl]
impl RWAOracle {
    // ==================== CONSTRUCTOR ====================
    pub fn __constructor(
        env: &Env,
        admin: Address,
        assets: Vec<Asset>,
        base: Asset,
        decimals: u32,
        resolution: u32,
    ) -> Result<(), Error> {
        if decimals < MIN_DECIMALS || decimals > MAX_DECIMALS {
            panic_with_error!(env, Error::InvalidDecimals);
        }

        if resolution < MIN_RESOLUTION {
            panic_with_error!(env, Error::InvalidResolution);
        }

        Admin::set_admin(env, &admin);

        let oracle = RWAOracleStorage::new(env, assets.clone(), base, decimals, resolution);
        RWAOracleStorage::set(env, &oracle);

        let empty: Map<u64, i128> = Map::new(env);

        for asset in assets.into_iter() {
            env.storage()
                .persistent()
                .set(&DataKey::Prices(asset), &empty);
        }

        Ok(())
    }

    // ==================== ADMIN ====================
    pub fn upgrade(env: &Env, new_wasm_hash: BytesN<32>) {
        Admin::upgrade(env, new_wasm_hash);
    }

    pub fn admin(env: &Env) -> Address {
        Admin::get_admin(env)
    }

    pub fn get_pending_admin(env: &Env) -> Option<Address> {
        Admin::get_pending_admin(env)
    }

    pub fn propose_admin(env: &Env, new_admin: Address) {
        Admin::propose_admin(env, &new_admin);
    }

    pub fn accept_admin(env: &Env) {
        Admin::accept_admin(env);
    }

    pub fn pause(env: &Env) {
        Admin::pause(env);
    }

    pub fn unpause(env: &Env) {
        Admin::unpause(env);
    }

    pub fn is_paused(env: &Env) -> bool {
        Admin::is_paused(env)
    }

    // ==================== RWA STALENESS APIs ====================
    pub fn max_staleness(env: &Env) -> u64 {
        RWAOracleStorage::get(env).max_staleness
    }

    pub fn set_max_staleness(env: &Env, max_seconds: u64) {
        Admin::set_max_staleness(env, max_seconds);
    }

    pub fn is_price_fresh(env: &Env, asset: Asset) -> bool {
        if let Some(last) = IsSep40::lastprice(env, asset.clone()) {
            let max = Self::max_staleness(env);
            let now = env.ledger().timestamp();
            now <= last.timestamp + max
        } else {
            false
        }
    }

    pub fn lastprice_if_fresh(env: &Env, asset: Asset) -> Option<PriceData> {
        if Self::is_price_fresh(env, asset.clone()) {
            IsSep40::lastprice(env, asset)
        } else {
            None
        }
    }

    // ==================== RWA METADATA APIs ====================
    fn assert_registered_asset(env: &Env, asset_id: &Symbol) {
        let storage = RWAOracleStorage::get(env);
        let candidate = Asset::Other(asset_id.clone());
        let found = storage.assets.iter().any(|a| a == &candidate);
        if !found {
            panic_with_error!(env, Error::AssetNotRegistered);
        }
    }

    pub fn set_rwa_metadata(env: &Env, asset_id: Symbol, metadata: RWAMetadata) {
        Admin::require_admin(env);
        Admin::require_not_paused(env);
        if metadata.asset_id != asset_id {
            panic_with_error!(env, Error::InvalidMetadata);
        }

        Self::assert_registered_asset(env, &asset_id);

        let mut storage = RWAOracleStorage::get(env);

        // Remove previous token->asset mapping if token changed
        if let Some(prev) = storage.rwa_metadata.get(&asset_id) {
            let prev_token = prev.tokenization_info.token_contract.clone();
            let new_token = metadata.tokenization_info.token_contract.clone();
            if prev_token != new_token {
                if let Some(prev_addr) = prev_token {
                    env.storage()
                        .persistent()
                        .remove(&DataKey::TokenToAsset(prev_addr));
                }
            }
        }

        if let Some(addr) = metadata.tokenization_info.token_contract.clone() {
            env.storage()
                .persistent()
                .set(&DataKey::TokenToAsset(addr), &asset_id);
        }

        storage
            .rwa_metadata
            .set(asset_id.clone(), metadata.clone());
        storage
            .asset_types
            .set(Asset::Other(asset_id.clone()), metadata.asset_type.clone());

        RWAOracleStorage::set(env, &storage);
        Admin::extend_instance_ttl(env);

        if let Some(addr) = metadata.tokenization_info.token_contract {
            Self::extend_persistent_ttl(env, &DataKey::TokenToAsset(addr));
        }
    }

    pub fn try_get_rwa_metadata(env: &Env, asset_id: Symbol) -> Result<RWAMetadata, Error> {
        Self::assert_registered_asset(env, &asset_id);
        let storage = RWAOracleStorage::get(env);
        match storage.rwa_metadata.get(&asset_id) {
            Some(metadata) => Ok(metadata),
            None => Err(Error::AssetNotFound),
        }
    }

    pub fn get_rwa_metadata(env: &Env, asset_id: Symbol) -> RWAMetadata {
        Self::try_get_rwa_metadata(env, asset_id).unwrap()
    }

    pub fn get_rwa_asset_type(env: &Env, asset: Asset) -> Option<RWAAssetType> {
        let storage = RWAOracleStorage::get(env);
        storage.asset_types.get(&asset)
    }

    pub fn get_all_rwa_assets(env: &Env) -> Vec<Symbol> {
        let storage = RWAOracleStorage::get(env);
        let mut result: Vec<Symbol> = Vec::new(env);
        for id in storage.rwa_metadata.keys().iter() {
            result.push_back(id.clone());
        }
        result
    }

    pub fn try_get_tokenization_info(
        env: &Env,
        asset_id: Symbol,
    ) -> Result<TokenizationInfo, Error> {
        let metadata = Self::try_get_rwa_metadata(env, asset_id)?;
        Ok(metadata.tokenization_info)
    }

    pub fn get_tokenization_info(env: &Env, asset_id: Symbol) -> TokenizationInfo {
        Self::try_get_tokenization_info(env, asset_id).unwrap()
    }

    pub fn try_get_asset_id_from_token(
        env: &Env,
        token: Address,
    ) -> Result<Symbol, Error> {
        match env.storage().persistent().get(&DataKey::TokenToAsset(token)) {
            Some(asset_id) => Ok(asset_id),
            None => Err(Error::AssetNotFound),
        }
    }

    pub fn get_asset_id_from_token(env: &Env, token: Address) -> Symbol {
        Self::try_get_asset_id_from_token(env, token).unwrap()
    }

    pub fn update_tokenization_info(
        env: &Env,
        asset_id: Symbol,
        token_info: TokenizationInfo,
    ) {
        Admin::require_admin(env);
        Admin::require_not_paused(env);

        let mut metadata = Self::try_get_rwa_metadata(env, asset_id.clone()).unwrap();

        let old_token = metadata.tokenization_info.token_contract.clone();
        let new_token = token_info.token_contract.clone();

        metadata.tokenization_info = token_info;
        metadata.updated_at = env.ledger().timestamp();

        Self::set_rwa_metadata(env, asset_id.clone(), metadata);

        if let Some(old_addr) = old_token {
            if !Some(old_addr.clone()).eq(&new_token) {
                env.storage().persistent().remove(&DataKey::TokenToAsset(old_addr));
            }
        }
        if let Some(new_addr) = new_token {
            env.storage()
                .persistent()
                .set(&DataKey::TokenToAsset(new_addr.clone()), &asset_id);
            Self::extend_persistent_ttl(env, &DataKey::TokenToAsset(new_addr));
        }
    }

    // ==================== INTERNAL ====================
    fn set_asset_price_internal(env: &Env, asset_id: Asset, price: i128, timestamp: u64) {
        if price <= 0 {
            panic_with_error!(env, Error::InvalidPrice);
        }

        let current_time = env.ledger().timestamp();

        if timestamp > current_time + MAX_TIMESTAMP_DRIFT_SECONDS {
            panic_with_error!(env, Error::TimestampInFuture);
        }

        if let Some(last) = <Self as IsSep40>::lastprice(env, asset_id.clone()) {
            if timestamp <= last.timestamp {
                panic_with_error!(env, Error::TimestampTooOld);
            }
        }

        let mut prices = Self::get_asset_price(env, asset_id.clone())
            .unwrap_or_else(|| panic_with_error!(env, Error::AssetNotFound));

        while prices.len() >= MAX_PRICE_HISTORY {
            if let Some(oldest) = prices.keys().iter().next() {
                prices.remove(oldest);
            } else {
                break;
            }
        }

        prices.set(timestamp, price);

        env.storage()
            .persistent()
            .set(&DataKey::Prices(asset_id.clone()), &prices);

        Admin::extend_instance_ttl(env);
        Self::extend_persistent_ttl(env, &DataKey::Prices(asset_id));
    }

    fn get_asset_price(env: &Env, asset_id: Asset) -> Option<Map<u64, i128>> {
        env.storage().persistent().get(&DataKey::Prices(asset_id))
    }

    fn extend_persistent_ttl(env: &Env, key: &DataKey) {
        env.storage().persistent().extend_ttl(
            key,
            PERSISTENT_LIFETIME_THRESHOLD,
            PERSISTENT_BUMP_AMOUNT,
        );
    }
}

//
// ==================== SEP-40 IMPLEMENTATION ====================
//

#[contractimpl]
impl IsSep40 for RWAOracle {
    fn assets(env: &Env) -> Vec<Asset> {
        RWAOracleStorage::get(env).assets
    }

    fn base(env: &Env) -> Asset {
        RWAOracleStorage::get(env).base
    }

    fn decimals(env: &Env) -> u32 {
        RWAOracleStorage::get(env).decimals
    }

    fn resolution(env: &Env) -> u32 {
        RWAOracleStorage::get(env).resolution
    }

    fn lastprice(env: &Env, asset: Asset) -> Option<PriceData> {
        let prices = Self::get_asset_price(env, asset)?;
        let (timestamp, price) = prices.iter().last()?;
        Some(PriceData { price, timestamp })
    }

    fn price(env: &Env, asset: Asset, timestamp: u64) -> Option<PriceData> {
        let prices = Self::get_asset_price(env, asset)?;
        let price = prices.get(timestamp)?;
        Some(PriceData { price, timestamp })
    }

    fn prices(env: &Env, asset: Asset, records: u32) -> Option<Vec<PriceData>> {
        let prices = Self::get_asset_price(env, asset)?;
        let mut result = Vec::new(env);

        for (ts, price) in prices.iter().rev().take(records as usize) {
            result.push_back(PriceData {
                price,
                timestamp: ts,
            });
        }

        Some(result)
    }
}

//
// ==================== ADMIN SEP-40 ====================
//

#[contractimpl]
impl IsSep40Admin for RWAOracle {
    fn add_assets(env: &Env, assets: Vec<Asset>) {
        Admin::require_admin(env);
        Admin::require_not_paused(env);

        let mut oracle = RWAOracleStorage::get(env);

        for asset in assets.iter() {
            oracle.assets.push_back(asset.clone());

            let empty: Map<u64, i128> = Map::new(env);

            env.storage()
                .persistent()
                .set(&DataKey::Prices(asset.clone()), &empty);
        }

        RWAOracleStorage::set(env, &oracle);
    }

    fn set_asset_price(env: &Env, asset: Asset, price: i128, timestamp: u64) {
        Admin::require_admin(env);
        Admin::require_not_paused(env);
        Self::set_asset_price_internal(env, asset, price, timestamp);
    }
}
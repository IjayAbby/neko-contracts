#![cfg_attr(not(feature = "std"), no_std)]

use soroban_sdk::{
    contractimpl, contracttype, vec, Env, Map, Vec, Symbol, Address, BytesN, Bytes, panic_with_error,
    IntoVal, RawVal, Panic, TryIntoVal, ContractData, BigInt, BigIntOps, Maps,
};

mod sep40 {
    soroban_sdk::contractimport!(
        file = "../sep40/interface.rs"
        file = "../sep40/admin_interface.rs"
    );
}
use sep40::{IsSep40, IsSep40Admin, Price, Asset};

pub mod storage {
    use super::*;

    #[contracttype]
    pub enum DataKey {
        Admin,
        Paused,
        MaxStaleness,
        Prices,
        RwaMetadata,
        TokenToAsset,
        AssetToToken,
    }

    #[contracttype]
    pub struct RwaMetadata {
        pub asset_type: Symbol,
        pub tokenization_info: Symbol,
        pub extra: Symbol,
    }

    #[contracttype]
    pub enum Error {
        Unauthorized,
        Paused,
        AlreadyPaused,
        NotPaused,
        AssetAlreadyRegistered,
        AssetNotFound,
        PriceNotFound,
        PriceStale,
        MissingBaseAsset,
        MissingQuoteAsset,
        InvalidBaseAsset,
        InvalidQuoteAsset,
        InvalidAmount,
    }
}
use storage::{DataKey, RwaMetadata, Error};

#[derive(Clone)]
pub struct RWAOracle;

impl RWAOracle {
    fn admin(env: &Env) -> Address {
        env.storage().get(&DataKey::Admin).unwrap().unwrap()
    }

    fn assert_admin(env: &Env) {
        let caller = env.invoker();
        let admin = Self::admin(env);
        if caller != admin {
            panic_with_error!(env, Error::Unauthorized)
        }
    }

    fn is_paused(env: &Env) -> bool {
        env.storage().get(&DataKey::Paused).unwrap().unwrap_or(false)
    }

    fn assert_not_paused(env: &Env) {
        if Self::is_paused(env) {
            panic_with_error!(env, Error::Paused)
        }
    }

    fn set_price_internal(env: &Env, asset: Asset, price: Price) {
        let mut prices: Map<Asset, Price> = env.storage().get(&DataKey::Prices).unwrap_or_else(|| Map::new(env));
        prices.set(asset.clone(), price.clone());
        env.storage().set(&DataKey::Prices, prices);
        let now = env.ledger().timestamp();
        env.storage().set(&DataKey::Prices, prices);
        env.storage().set(&DataKey::Prices, prices);
        env.storage().set(&DataKey::Prices, prices);
    }

    fn get_price_internal(env: &Env, asset: &Asset) -> Result<Price, Error> {
        let prices: Map<Asset, Price> = env.storage().get(&DataKey::Prices).unwrap_or_else(|| Map::new(env));
        match prices.get(asset) {
            Some(p) => Ok(p),
            None => Err(Error::PriceNotFound),
        }
    }

    fn assert_asset_registered(env: &Env, asset: &Asset) -> Result<(), Error> {
        let metadata: Map<Asset, RwaMetadata> = env.storage().get(&DataKey::RwaMetadata).unwrap_or_else(|| Map::new(env));
        if metadata.has_key(asset) {
            Ok(())
        } else {
            Err(Error::AssetNotFound)
        }
    }

    fn ensure_asset_registered(env: &Env, asset: &Asset) {
        if let Err(e) = Self::assert_asset_registered(env, asset) {
            panic_with_error!(env, e)
        }
    }

    fn ensure_not_paused(env: &Env) {
        if Self::is_paused(env) {
            panic_with_error!(env, Error::Paused)
        }
    }

    fn get_max_staleness(env: &Env) -> u64 {
        env.storage().get(&DataKey::MaxStaleness).unwrap_or(0u64)
    }

    fn get_asset_price(env: &Env, asset: &Asset) -> Result<Price, Error> {
        let price = Self::get_price_internal(env, asset)?;
        let max_staleness = Self::get_max_staleness(env);
        let last_updated = price.timestamp;
        let now = env.ledger().timestamp();
        if now - last_updated > max_staleness {
            Err(Error::PriceStale)
        } else {
            Ok(price)
        }
    }

    fn load_rwa_metadata(env: &Env) -> Map<Asset, RwaMetadata> {
        env.storage().get(&DataKey::RwaMetadata).unwrap_or_else(|| Map::new(env))
    }

    fn load_token_to_asset(env: &Env) -> Map<BytesN<32>, Asset> {
        env.storage().get(&DataKey::TokenToAsset).unwrap_or_else(|| Map::new(env))
    }

    fn load_asset_to_token(env: &Env) -> Map<Asset, BytesN<32>> {
        env.storage().get(&DataKey::AssetToToken).unwrap_or_else(|| Map::new(env))
    }
}

#[contractimpl]
impl RWAOracle {
    pub fn initialize(env: Env, admin: Address, max_staleness: u64) {
        if env.storage().has(&DataKey::Admin) {
            panic_with_error!(env, Error::Unauthorized)
        }
        env.storage().set(&DataKey::Admin, admin);
        env.storage().set(&DataKey::Paused, false);
        env.storage().set(&DataKey::MaxStaleness, max_staleness);
        env.storage().set(&DataKey::Prices, Map::new(&env));
        env.storage().set(&DataKey::RwaMetadata, Map::new(&env));
        env.storage().set(&DataKey::TokenToAsset, Map::new(&env));
        env.storage().set(&DataKey::AssetToToken, Map::new(&env));
    }

    pub fn pause(env: Env) {
        Self::assert_admin(&env);
        if Self::is_paused(&env) {
            panic_with_error!(env, Error::AlreadyPaused)
        }
        env.storage().set(&DataKey::Paused, true);
    }

    pub fn unpause(env: Env) {
        Self::assert_admin(&env);
        if !Self::is_paused(&env) {
            panic_with_error!(env, Error::NotPaused)
        }
        env.storage().set(&DataKey::Paused, false);
    }

    pub fn set_max_staleness(env: Env, max_staleness: u64) {
        Self::assert_admin(&env);
        env.storage().set(&DataKey::MaxStaleness, max_staleness);
    }

    pub fn get_max_staleness(env: Env) -> u64 {
        env.storage().get(&DataKey::MaxStaleness).unwrap_or(0u64)
    }

    pub fn is_asset_price_fresh(env: Env, asset: Asset) -> bool {
        if let Ok(price) = Self::get_asset_price(&env, &asset) {
            true
        } else {
            false
        }
    }

    pub fn get_last_price_if_fresh(env: Env, asset: Asset) -> Result<Price, Error> {
        Self::get_asset_price(&env, &asset)
    }

    pub fn set_asset_price(env: Env, asset: Asset, price: Price) {
        Self::assert_admin(&env);
        Self::ensure_not_paused(&env);
        self::RWAOracle::set_price_internal(&env, asset, price);
    }

    pub fn register_asset(
        env: Env,
        asset: Asset,
        rwa_asset_type: Symbol,
        tokenization_info: Symbol,
        extra: Symbol,
        token_id: BytesN<32>,
    ) {
        Self::assert_admin(&env);
        Self::ensure_not_paused(&env);

        let mut metadata = Self::load_rwa_metadata(&env);
        if metadata.has_key(&asset) {
            panic_with_error!(env, Error::AssetAlreadyRegistered)
        }

        let rwametadata = RwaMetadata {
            asset_type: rwa_asset_type,
            tokenization_info,
            extra,
        };
        metadata.set(asset.clone(), rwametadata);
        env.storage().set(&DataKey::RwaMetadata, metadata);

        let mut tok_to_asset = Self::load_token_to_asset(&env);
        let mut asset_to_tok = Self::load_asset_to_token(&env);
        tok_to_asset.set(token_id.clone(), asset.clone());
        asset_to_tok.set(asset.clone(), token_id.clone());
        env.storage().set(&DataKey::TokenToAsset, tok_to_asset);
        env.storage().set(&DataKey::AssetToToken, asset_to_tok);
    }

    pub fn get_rwa_metadata(env: Env, asset: Asset) -> Result<RwaMetadata, Error> {
        let metadata = Self::load_rwa_metadata(&env);
        metadata.get(asset).ok_or(Error::AssetNotFound)
    }

    pub fn get_rwa_asset_type(env: Env, asset: Asset) -> Result<Symbol, Error> {
        let data = Self::get_rwa_metadata(env, asset)?;
        Ok(data.asset_type)
    }

    pub fn get_all_rwa_assets(env: Env) -> Vec<Asset> {
        let metadata: Map<Asset, RwaMetadata> = Self::load_rwa_metadata(&env);
        metadata.keys()
    }

    pub fn get_tokenization_info(env: Env, asset: Asset) -> Result<Symbol, Error> {
        let data = Self::get_rwa_metadata(env, asset)?;
        Ok(data.tokenization_info)
    }

    pub fn update_tokenization_info(env: Env, asset: Asset, tokenization_info: Symbol) {
        Self::assert_admin(&env);
        Self::ensure_not_paused(&env);

        let mut metadata = Self::load_rwa_metadata(&env);
        let mut existing = metadata.get(asset.clone()).unwrap_or_else(|| panic_with_error!(env, Error::AssetNotFound));
        existing.tokenization_info = tokenization_info;
        metadata.set(asset, existing);
        env.storage().set(&DataKey::RwaMetadata, metadata);
    }

    pub fn get_asset_id_from_token(env: Env, token_id: BytesN<32>) -> Result<Asset, Error> {
        let tok_to_asset = Self::load_token_to_asset(&env);
        tok_to_asset.get(token_id).ok_or(Error::AssetNotFound)
    }
}

impl IsSep40 for RWAOracle {
    fn base_asset(env: Env) -> Asset {
        let base = Symbol::new(&env, "RWA");
        Asset::Native
    }

    fn quote_asset(env: Env) -> Asset {
        Asset::Native
    }

    fn decimals(env: Env, asset: Asset) -> u32 {
        let meta = RWAOracle::get_rwa_metadata(env.clone(), asset).unwrap();
        let type_sym = meta.asset_type;
        if type_sym == Symbol::new(&env, "asset") {
            8
        } else {
            7
        }
    }

    fn resolution(env: Env, asset: Asset) -> u64 {
        1
    }

    fn last_price(env: Env, asset: Asset) -> Price {
        RWAOracle::get_last_price_if_fresh(env.clone(), asset).unwrap()
    }

    fn price(env: Env, asset: Asset) -> Price {
        RWAOracle::get_asset_price(&env, &asset).unwrap()
    }

    fn prices(env: Env, assets: Vec<Asset>) -> Vec<Price> {
        assets
            .iter()
            .map(|a| RWAOracle::get_asset_price(&env, a).unwrap())
            .collect()
    }
}

impl IsSep40Admin for RWAOracle {
    fn add_asset(
        env: Env,
        base_asset: Asset,
        quote_asset: Asset,
        price: Price,
    ) -> Result<(), Error> {
        RWAOracle::assert_admin(&env);
        RWAOracle::ensure_not_paused(&env);
        RWAOracle::set_price_internal(&env, base_asset.clone(), price.clone());
        Ok(())
    }

    fn set_asset_price(env: Env, base_asset: Asset, quote_asset: Asset, price: Price) -> Result<(), Error> {
        RWAOracle::assert_admin(&env);
        RWAOracle::ensure_not_paused(&env);
        RWAOracle::set_price_internal(&env, base_asset.clone(), price.clone());
        Ok(())
    }
}
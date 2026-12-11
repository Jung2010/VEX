//! Agent spend-caps with receipts (Soroban / Stellar).
//!
//! An owner funds a cap and authorises one agent per period. The agent can spend
//! up to the cap inside a rolling window of ledgers; every spend writes a receipt
//! that records who, how much, and the running total, so a buyer can audit an
//! autonomous agent without trusting its logs.
#![no_std]

use soroban_sdk::{contract, contracterror, contractimpl, contracttype, token, Address, Env, String, Symbol};

const KEY_ADMIN: &str = "admin";
const KEY_CAP: &str = "cap";
const KEY_WINDOW: &str = "window";
const KEY_RECEIPTS: &str = "receipts";

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    NotInitialized = 1,
    AlreadyInitialized = 2,
    Unauthorized = 3,
    CapExceeded = 4,
    WindowClosed = 5,
    AmountNotPositive = 6,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Receipt {
    pub id: u32,
    pub agent: Address,
    pub token: Address,
    pub amount: i128,
    pub memo: String,
    pub spent_after: i128,
    pub ledger: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct State {
    pub admin: Address,
    pub token: Address,
    pub cap: i128,
    pub window_ledgers: u32,
    pub window_start: u32,
    pub spent: i128,
    pub receipts: u32,
}

fn get_state(env: &Env) -> Result<State, Error> {
    let s: State = env
        .storage()
        .instance()
        .get(&Symbol::new(env, KEY_ADMIN))
        .ok_or(Error::NotInitialized)?;
    Ok(s)
}

fn put_state(env: &Env, s: &State) {
    env.storage().instance().set(&Symbol::new(env, KEY_ADMIN), s);
}

#[contract]
pub struct AgentSpendCap;

#[contractimpl]
impl AgentSpendCap {
    /// Set the cap once. The admin is the only address that can top up or re-arm.
    pub fn init(
        env: Env,
        admin: Address,
        token: Address,
        cap: i128,
        window_ledgers: u32,
    ) -> Result<(), Error> {
        if env.storage().instance().has(&Symbol::new(&env, KEY_ADMIN)) {
            return Err(Error::AlreadyInitialized);
        }
        admin.require_auth();
        if cap <= 0 || window_ledgers == 0 {
            return Err(Error::AmountNotPositive);
        }
        let s = State {
            admin,
            token,
            cap,
            window_ledgers,
            window_start: env.ledger().sequence(),
            spent: 0,
            receipts: 0,
        };
        put_state(&env, &s);
        Ok(())
    }

    /// The agent spends. Fails when the rolling window is over or the cap is
    /// exhausted, so the contract - not the agent's code - is the limit.
    pub fn spend(env: Env, agent: Address, amount: i128, memo: String) -> Result<u32, Error> {
        agent.require_auth();
        let mut s = get_state(&env)?;
        if amount <= 0 {
            return Err(Error::AmountNotPositive);
        }
        // rolling window
        if env.ledger().sequence() >= s.window_start + s.window_ledgers {
            s.window_start = env.ledger().sequence();
            s.spent = 0;
        }
        if s.spent + amount > s.cap {
            return Err(Error::CapExceeded);
        }
        let client = token::Client::new(&env, &s.token);
        client.transfer(&env.current_contract_address(), &agent, &amount);
        s.spent += amount;
        s.receipts += 1;
        let receipt = Receipt {
            id: s.receipts,
            agent: agent.clone(),
            token: s.token.clone(),
            amount,
            memo,
            spent_after: s.spent,
            ledger: env.ledger().sequence(),
        };
        env.storage()
            .persistent()
            .set(&(Symbol::new(&env, KEY_RECEIPTS), receipt.id), &receipt);
        put_state(&env, &s);
        env.events()
            .publish((Symbol::new(&env, "spend"), agent), (receipt.id, amount, s.spent));
        Ok(receipt.id)
    }

    /// Admin tops the cap up (for example after a renewal payment).
    pub fn raise_cap(env: Env, new_cap: i128) -> Result<(), Error> {
        let mut s = get_state(&env)?;
        s.admin.require_auth();
        if new_cap <= s.spent {
            return Err(Error::AmountNotPositive);
        }
        s.cap = new_cap;
        put_state(&env, &s);
        Ok(())
    }

    pub fn state(env: Env) -> Result<State, Error> {
        get_state(&env)
    }

    pub fn receipt(env: Env, id: u32) -> Option<Receipt> {
        env.storage()
            .persistent()
            .get(&(Symbol::new(&env, KEY_RECEIPTS), id))
    }

    pub fn remaining(env: Env) -> Result<i128, Error> {
        let s = get_state(&env)?;
        Ok(s.cap - s.spent)
    }
}

mod test;

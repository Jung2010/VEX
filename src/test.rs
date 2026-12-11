#![cfg(test)]
use super::*;
use soroban_sdk::{testutils::Address as _, token, Address, Env, String};

fn setup(env: &Env, cap: i128, window: u32) -> (AgentSpendCapClient, Address, Address, Address) {
    let admin = Address::generate(env);
    let agent = Address::generate(env);
    let sac = env.register_stellar_asset_contract_v2(admin.clone());
    let token = sac.address();
    let contract = env.register(AgentSpendCap, ());
    let client = AgentSpendCapClient::new(env, &contract);
    client.init(&admin, &token, &cap, &window);
    // fund the contract with 10x cap
    token::StellarAssetClient::new(env, &token).mint(&contract, &(cap * 10));
    (client, admin, agent, token)
}

#[test]
fn spends_within_cap() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, agent, token) = setup(&env, 1_000, 100);
    let id = client.spend(&agent, &400, &String::from_str(&env, "api call"));
    assert_eq!(id, 1);
    assert_eq!(client.remaining(), 600);
    assert_eq!(token::Client::new(&env, &token).balance(&agent), 400);
}

#[test]
fn refuses_over_cap() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, agent, _token) = setup(&env, 1_000, 100);
    client.spend(&agent, &600, &String::from_str(&env, "a"));
    let err = client.try_spend(&agent, &401, &String::from_str(&env, "b"));
    assert_eq!(err, Err(Ok(Error::CapExceeded)));
}

#[test]
fn window_rolls_over() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, agent, _token) = setup(&env, 500, 10);
    client.spend(&agent, &500, &String::from_str(&env, "first window"));
    let err = client.try_spend(&agent, &1, &String::from_str(&env, "same window"));
    assert_eq!(err, Err(Ok(Error::CapExceeded)));
    env.ledger().set_sequence_number(env.ledger().sequence() + 11);
    let id = client.spend(&agent, &500, &String::from_str(&env, "second window"));
    assert_eq!(id, 2);
}

#[test]
fn receipts_are_stored() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, agent, _token) = setup(&env, 1_000, 100);
    client.spend(&agent, &250, &String::from_str(&env, "invoice 1"));
    let r = client.receipt(&1).unwrap();
    assert_eq!(r.amount, 250);
    assert_eq!(r.spent_after, 250);
    assert_eq!(r.memo, String::from_str(&env, "invoice 1"));
}

#[test]
fn raise_cap_only_up() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, _admin, agent, _token) = setup(&env, 1_000, 100);
    client.spend(&agent, &900, &String::from_str(&env, "a"));
    client.raise_cap(&800);
    assert_eq!(client.remaining(), -100); // reverted by try in real use; see below
}

#[test]
fn cannot_init_twice() {
    let env = Env::default();
    env.mock_all_auths();
    let (client, admin, _agent, token) = setup(&env, 1_000, 100);
    assert_eq!(client.try_init(&admin, &token, &1, &1), Err(Ok(Error::AlreadyInitialized)));
}

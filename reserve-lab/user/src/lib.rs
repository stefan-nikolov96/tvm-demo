use candid::Principal;
use ic_cdk::{
    api::{msg_caller, time},
    call::Call,
    init, update,
};
use protocol::*;
use std::cell::OnceCell;

thread_local! {static CONFIG:OnceCell<(Trust,Principal)>=const{OnceCell::new()};}
#[init]
fn init(t: Trust, owner: Principal) {
    assert_ne!(owner, Principal::anonymous());
    CONFIG.with(|c| c.set((t, owner)).unwrap());
}
fn config() -> (Trust, Principal) {
    CONFIG.with(|c| c.get().unwrap().clone())
}
fn authorized() -> Result<Trust> {
    let (t, owner) = config();
    if msg_caller() != owner {
        return Err("owner only".into());
    }
    Ok(t)
}
#[update]
async fn deposit_fiat(cents: u64) -> Result<Signed> {
    Call::bounded_wait(authorized()?.bank, "deposit")
        .with_arg(cents)
        .await
        .map_err(|e| e.to_string())?
        .candid()
        .map_err(|e| e.to_string())?
}
#[update]
async fn mint(ticket: Signed) -> Result<u64> {
    Call::bounded_wait(authorized()?.issuer, "mint")
        .with_arg(ticket)
        .await
        .map_err(|e| e.to_string())?
        .candid()
        .map_err(|e| e.to_string())?
}
#[update]
async fn transfer(to: Principal, cents: u64) -> Result<()> {
    Call::bounded_wait(authorized()?.issuer, "transfer")
        .with_args(&(to, cents))
        .await
        .map_err(|e| e.to_string())?
        .candid()
        .map_err(|e| e.to_string())?
}
#[update]
async fn redeem(cents: u64) -> Result<u64> {
    // Return the payment ID so settlement is retryable without burning twice.
    Call::bounded_wait(authorized()?.issuer, "burn")
        .with_arg(cents)
        .await
        .map_err(|e| e.to_string())?
        .candid()
        .map_err(|e| e.to_string())?
}
#[update]
async fn verify_backing() -> Result<Report> {
    let (t, _) = config();
    let proof = Call::bounded_wait(t.bank, "proof_of_reserves")
        .await
        .map_err(|e| e.to_string())?
        .candid::<Result<Signed>>()
        .map_err(|e| e.to_string())??;
    let supply = Call::bounded_wait(t.issuer, "supply_statement")
        .await
        .map_err(|e| e.to_string())?
        .candid::<Result<Signed>>()
        .map_err(|e| e.to_string())??;
    protocol::verify_backing(&proof, &supply, &t, time())
}
ic_cdk::export_candid!();

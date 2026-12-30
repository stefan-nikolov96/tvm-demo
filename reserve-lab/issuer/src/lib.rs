use candid::Principal;
use ed25519_dalek::SigningKey;
use ic_cdk::{
    api::{canister_self, msg_caller, time},
    call::Call,
    init, query, update,
};
use protocol::*;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

struct Ledger {
    trust: Trust,
    key: SigningKey,
    balances: BTreeMap<Principal, u64>,
    consumed: BTreeSet<u64>,
    revision: u64,
    supply: u64,
    burned: u64,
    pending: BTreeMap<u64, (Principal, u64)>,
}
thread_local! {static STATE:RefCell<Option<Ledger>>=const{RefCell::new(None)};}
fn with<T>(f: impl FnOnce(&mut Ledger) -> T) -> T {
    STATE.with_borrow_mut(|s| f(s.as_mut().unwrap()))
}

#[init]
fn init(t: Trust, secret: Key) {
    assert_eq!(canister_self(), t.issuer);
    let key = SigningKey::from_bytes(&secret);
    assert_eq!(key.verifying_key().to_bytes(), t.issuer_key);
    STATE.set(Some(Ledger {
        trust: t,
        key,
        balances: BTreeMap::new(),
        consumed: BTreeSet::new(),
        revision: 1,
        supply: 0,
        burned: 0,
        pending: BTreeMap::new(),
    }))
}

async fn current_proof() -> Result<Signed> {
    let bank = with(|s| s.trust.bank);
    Call::bounded_wait(bank, "proof_of_reserves")
        .await
        .map_err(|e| e.to_string())?
        .candid::<Result<Signed>>()
        .map_err(|e| e.to_string())?
}

#[update]
async fn mint(ticket: Signed) -> Result<u64> {
    let owner = msg_caller();
    let d = with(|s| receipt(&ticket, &s.trust, owner))?;
    let proof = current_proof().await?;
    // No outgoing calls between checking the live ledger and recording the mint.
    with(|s| {
        let c = certificate(&proof, &s.trust, time())?;
        if c.scope.revision < s.revision
            || d.scope.revision > c.scope.revision
            || d.scope.at_ns > c.scope.at_ns
        {
            return Err("obsolete reserves".into());
        }
        if s.consumed.contains(&d.scope.revision) {
            return Err("deposit already minted".into());
        }
        let next = s.supply.checked_add(d.cents).ok_or("overflow")?;
        if next > c.remaining_limit(s.burned)? {
            return Err("mint cap exceeded".into());
        }
        s.consumed.insert(d.scope.revision);
        *s.balances.entry(owner).or_default() += d.cents;
        s.supply = next;
        s.revision = c.scope.revision;
        Ok(next)
    })
}
#[update]
fn transfer(to: Principal, cents: u64) -> Result<()> {
    with(|s| {
        if to == Principal::anonymous() || cents == 0 {
            return Err("invalid transfer".into());
        }
        let from = s.balances.get_mut(&msg_caller()).ok_or("no balance")?;
        *from = from.checked_sub(cents).ok_or("insufficient balance")?;
        *s.balances.entry(to).or_default() += cents;
        Ok(())
    })
}
#[update]
fn burn(cents: u64) -> Result<u64> {
    with(|s| {
        if cents == 0 {
            return Err("zero burn".into());
        }
        let owner = msg_caller();
        let balance = s.balances.get_mut(&owner).ok_or("no balance")?;
        let id = s.burned.checked_add(cents).ok_or("overflow")?;
        *balance = balance.checked_sub(cents).ok_or("insufficient balance")?;
        s.supply -= cents;
        s.burned = id;
        s.pending.insert(id, (owner, cents));
        Ok(id)
    })
}
// Any relayer can retry a payment. Its destination is fixed by the burn.
#[update]
async fn settle(id: u64) -> Result<()> {
    let (bank, payment) = with(|s| (s.trust.bank, s.pending.get(&id).copied()));
    let (owner, cents) = payment.ok_or("no pending payment")?;
    Call::bounded_wait(bank, "withdraw")
        .with_args(&(id, owner, cents))
        .await
        .map_err(|e| e.to_string())?
        .candid::<Result<()>>()
        .map_err(|e| e.to_string())??;
    with(|s| s.pending.remove(&id));
    Ok(())
}

#[update]
async fn supply_statement() -> Result<Signed> {
    let proof = current_proof().await?;
    with(|s| {
        let c = certificate(&proof, &s.trust, time())?;
        if c.scope.revision < s.revision {
            return Err("obsolete reserves".into());
        }
        s.revision = c.scope.revision;
        let scope = Scope {
            policy: POLICY.into(),
            bank: s.trust.bank,
            issuer: canister_self(),
            revision: s.revision,
            at_ns: time(),
        };
        Ok(Signed::sign(
            encode(&Supply {
                scope,
                certificate_signature: proof.signature,
                supply: s.supply,
                burned: s.burned,
            }),
            &s.key,
        ))
    })
}
#[query]
fn total_supply() -> u64 {
    with(|s| s.supply)
}
#[query]
fn balance_of(owner: Principal) -> u64 {
    with(|s| s.balances.get(&owner).copied().unwrap_or_default())
}
ic_cdk::export_candid!();

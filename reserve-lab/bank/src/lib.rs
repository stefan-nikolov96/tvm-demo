use candid::Principal;
use ed25519_dalek::SigningKey;
use ic_cdk::{
    api::{canister_self, msg_caller, time},
    init, query, update,
};
use protocol::*;
use std::{cell::RefCell, collections::BTreeMap};

struct Bank {
    trust: Trust,
    operator: Principal,
    key: SigningKey,
    fiat: BTreeMap<Principal, u64>,
    cash: u64,
    restricted: u64,
    paid_out: u64,
    revision: u64,
    payments: BTreeMap<u64, (Principal, u64)>,
    proof: Option<Signed>,
}
impl Bank {
    fn scope(&self) -> Scope {
        Scope {
            policy: POLICY.into(),
            bank: canister_self(),
            issuer: self.trust.issuer,
            revision: self.revision,
            at_ns: time(),
        }
    }
    fn changed(&mut self) {
        self.revision = self.revision.checked_add(1).unwrap();
        self.proof = None;
    }
}
thread_local! {static STATE:RefCell<Option<Bank>>=const{RefCell::new(None)};}
fn with<T>(f: impl FnOnce(&mut Bank) -> T) -> T {
    STATE.with_borrow_mut(|s| f(s.as_mut().unwrap()))
}

#[init]
fn init(t: Trust, secret: Key, operator: Principal, customer: Principal) {
    assert_eq!(canister_self(), t.bank);
    let key = SigningKey::from_bytes(&secret);
    assert_eq!(key.verifying_key().to_bytes(), t.bank_key);
    // Simulated bank starts with $100 restricted and $2,500 in the customer's checking account.
    STATE.set(Some(Bank {
        trust: t,
        operator,
        key,
        fiat: BTreeMap::from([(customer, 250_000)]),
        cash: 10_000,
        restricted: 10_000,
        paid_out: 0,
        revision: 1,
        payments: BTreeMap::new(),
        proof: None,
    }));
}

#[update]
fn deposit(cents: u64) -> Result<Signed> {
    with(|s| {
        let owner = msg_caller();
        let balance = s.fiat.get_mut(&owner).ok_or("unknown account")?;
        if cents == 0 || cents > *balance {
            return Err("invalid deposit".into());
        }
        *balance -= cents;
        s.cash = s.cash.checked_add(cents).unwrap();
        s.changed();
        let d = Deposit {
            scope: s.scope(),
            beneficiary: owner,
            cents,
        };
        Ok(Signed::sign(encode(&d), &s.key))
    })
}

// Only the local bank operator can request the private input or simulate a freeze.
#[update]
fn statement() -> Result<Signed> {
    with(|s| {
        if msg_caller() != s.operator {
            return Err("bank operator only".into());
        }
        let data = Statement {
            scope: s.scope(),
            cash: s.cash,
            restricted: s.restricted,
            paid_out: s.paid_out,
        };
        Ok(Signed::sign(encode(&data), &s.key))
    })
}
#[update]
fn restrict(cents: u64) -> Result<()> {
    with(|s| {
        if msg_caller() != s.operator || cents > s.cash {
            return Err("invalid restriction".into());
        }
        s.restricted = cents;
        s.changed();
        Ok(())
    })
}

#[update]
fn publish(proof: Signed) -> Result<()> {
    with(|s| {
        let c = certificate(&proof, &s.trust, time())?;
        if c.scope.revision != s.revision || c.paid_out != s.paid_out {
            return Err("obsolete reserves".into());
        }
        s.proof = Some(proof);
        Ok(())
    })
}
#[update]
fn proof_of_reserves() -> Result<Signed> {
    with(|s| s.proof.clone().ok_or("awaiting reserve certificate".into()))
}

#[update]
fn withdraw(id: u64, owner: Principal, cents: u64) -> Result<()> {
    with(|s| {
        if msg_caller() != s.trust.issuer {
            return Err("issuer only".into());
        }
        if let Some(old) = s.payments.get(&id) {
            return if *old == (owner, cents) {
                Ok(())
            } else {
                Err("conflicting payment".into())
            };
        }
        if cents == 0 || cents > s.cash - s.restricted {
            return Err("insufficient liquid reserves".into());
        }
        s.cash -= cents;
        s.paid_out = s.paid_out.checked_add(cents).unwrap();
        let balance = s.fiat.entry(owner).or_default();
        *balance = balance.checked_add(cents).unwrap();
        s.payments.insert(id, (owner, cents));
        s.changed();
        Ok(())
    })
}
#[query]
fn fiat_balance(owner: Principal) -> u64 {
    with(|s| s.fiat.get(&owner).copied().unwrap_or_default())
}
ic_cdk::export_candid!();

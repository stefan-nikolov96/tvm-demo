use candid::{CandidType, Principal};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

pub type Key = [u8; 32];
pub type Result<T> = std::result::Result<T, String>;
pub const TTL: u64 = 900_000_000_000; // 15 minutes, in IC nanoseconds
pub const POLICY: &str = "reserve-lab/tUSD-cents/cash-minus-restricted/v1";

#[derive(Clone, Debug, CandidType, Serialize, Deserialize)]
pub struct Trust {
    pub bank: Principal,
    pub issuer: Principal,
    pub bank_key: Key,
    pub issuer_key: Key,
    pub verifier_key: Key,
}
#[derive(Clone, Debug, CandidType, Serialize, Deserialize)]
pub struct Signed {
    pub message: Vec<u8>,
    pub signature: Vec<u8>,
}
impl Signed {
    pub fn sign(bytes: Vec<u8>, key: &SigningKey) -> Self {
        Self {
            signature: key.sign(&bytes).to_bytes().to_vec(),
            message: bytes,
        }
    }
    pub fn open<T: DeserializeOwned + Serialize>(&self, key: &Key) -> Result<T> {
        let pk = VerifyingKey::from_bytes(key).map_err(|_| "invalid key")?;
        let sig = Signature::from_slice(&self.signature).map_err(|_| "invalid signature length")?;
        pk.verify_strict(&self.message, &sig)
            .map_err(|_| "invalid signature")?;
        let data: T = decode(&self.message)?;
        if encode(&data) != self.message {
            return Err("noncanonical message".into());
        }
        Ok(data)
    }
}
pub fn encode(v: &impl Serialize) -> Vec<u8> {
    serde_json::to_vec(v).expect("serializable protocol value")
}
pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    serde_json::from_slice(bytes).map_err(|_| "invalid message".into())
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    pub policy: String,
    pub bank: Principal,
    pub issuer: Principal,
    pub revision: u64,
    pub at_ns: u64,
}
impl Scope {
    fn check(&self, t: &Trust) -> Result<()> {
        if self.policy != POLICY
            || self.bank != t.bank
            || self.issuer != t.issuer
            || self.revision == 0
        {
            return Err("wrong deployment or policy".into());
        }
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Statement {
    pub scope: Scope,
    pub cash: u64,
    pub restricted: u64,
    pub paid_out: u64,
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Capacity {
    pub scope: Scope,
    pub limit: u64,
    pub paid_out: u64,
    pub expires_ns: u64,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deposit {
    pub scope: Scope,
    pub beneficiary: Principal,
    pub cents: u64,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Supply {
    pub scope: Scope,
    pub certificate_signature: Vec<u8>,
    pub supply: u64,
    pub burned: u64,
}

pub fn evaluate(signed: &Signed, bank_key: &Key) -> Result<Capacity> {
    let s: Statement = signed.open(bank_key)?;
    if s.scope.policy != POLICY || s.scope.revision == 0 || s.scope.bank == s.scope.issuer {
        return Err("invalid policy or scope".into());
    }
    Ok(Capacity {
        expires_ns: s.scope.at_ns.checked_add(TTL).ok_or("time overflow")?,
        limit: s
            .cash
            .checked_sub(s.restricted)
            .ok_or("invalid restriction")?,
        paid_out: s.paid_out,
        scope: s.scope,
    })
}
pub fn certificate(proof: &Signed, t: &Trust, now: u64) -> Result<Capacity> {
    let c: Capacity = proof.open(&t.verifier_key)?;
    c.scope.check(t)?;
    if c.scope.at_ns > now
        || c.expires_ns <= now
        || c.expires_ns.checked_sub(c.scope.at_ns) != Some(TTL)
    {
        return Err("certificate outside validity window".into());
    }
    Ok(c)
}
pub fn receipt(s: &Signed, t: &Trust, owner: Principal) -> Result<Deposit> {
    let d: Deposit = s.open(&t.bank_key)?;
    d.scope.check(t)?;
    if d.beneficiary != owner || d.cents == 0 {
        return Err("wrong beneficiary or amount".into());
    }
    Ok(d)
}

impl Capacity {
    // An unpaid burn is still owed fiat. Also reserve for withdrawals since the snapshot.
    pub fn remaining_limit(&self, burned: u64) -> Result<u64> {
        let outstanding = burned
            .checked_sub(self.paid_out)
            .ok_or("inconsistent withdrawals")?;
        self.limit
            .checked_sub(outstanding)
            .ok_or_else(|| "insufficient reserves".into())
    }
}
#[derive(Serialize, Deserialize, Debug, CandidType)]
pub struct Report {
    pub supply: u64,
    pub limit: u64,
    pub revision: u64,
    pub backed: bool,
}
pub fn verify_backing(proof: &Signed, supply: &Signed, t: &Trust, now: u64) -> Result<Report> {
    let c = certificate(proof, t, now)?;
    let s: Supply = supply.open(&t.issuer_key)?;
    s.scope.check(t)?;
    if s.certificate_signature != proof.signature {
        return Err("supply signed for a different certificate".into());
    }
    if s.scope.revision > c.scope.revision || s.scope.at_ns < c.scope.at_ns || s.scope.at_ns > now {
        return Err("incompatible supply snapshot".into());
    }
    let limit = c.remaining_limit(s.burned)?;
    Ok(Report {
        supply: s.supply,
        limit,
        revision: c.scope.revision,
        backed: s.supply <= limit,
    })
}

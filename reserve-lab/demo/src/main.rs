use candid::{CandidType, Principal, decode_one, encode_args, utils::ArgumentEncoder};
use ed25519_dalek::SigningKey;
use pocket_ic::PocketIc;
use protocol::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs,
    io::{Read, Write},
    process::{Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    proof: Signed,
    supply: Signed,
}

fn random_key() -> SigningKey {
    let mut secret = [0; 32];
    fs::File::open("/dev/urandom")
        .unwrap()
        .read_exact(&mut secret)
        .unwrap();
    SigningKey::from_bytes(&secret)
}
fn save(path: &str, value: &impl Serialize) {
    fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap()
}
fn load<T: DeserializeOwned>(path: &str) -> T {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
        .try_into()
        .unwrap()
}

fn cli_check(signed: &Signed, key: &Key) {
    let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    let cli = std::env::var("TEEVM_CLI").unwrap();
    let result = Command::new(std::env::var("WASMTIME").unwrap())
        .args([
            "run",
            "-C",
            "cache=n",
            "-S",
            "http=y",
            "--env",
            "HOME=/",
            &cli,
            "--",
            "verify",
            "run",
            "--committed",
            &hex(&signed.message),
            "--public-key",
            &format!("ed25519:{}", hex(key)),
            "--signature",
            &format!("ed25519:{}", hex(&signed.signature)),
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "teeVM signature verification failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("simulate") => simulate(),
        Some(mode @ ("verify" | "history")) => {
            let dir = if mode == "history" && !std::path::Path::new("artifacts/trust.json").exists() {
                "samples"
            } else {
                "artifacts"
            };
            println!("Reading signed snapshots from {dir}/");
            let t: Trust = load(&format!("{dir}/trust.json"));
            let files: &[&str] = if mode == "history" {
                &["initial", "frozen", "evidence"]
            } else {
                &["evidence"]
            };
            for name in files {
                let e: Evidence = load(&format!("{dir}/{name}.json"));
                cli_check(&e.proof, &t.verifier_key);
                cli_check(&e.supply, &t.issuer_key);
                let at = if mode == "history" {
                    let s: Supply = e.supply.open(&t.issuer_key).expect("supply signature");
                    s.scope.at_ns
                } else {
                    now()
                };
                match verify_backing(&e.proof, &e.supply, &t, at) {
                    Ok(r) if r.backed || mode == "history" => {
                        let state = if r.backed { "BACKED" } else { "SHORTFALL" };
                        println!(
                            "{name}: {state} | supply {:.2} tUSD | eligible ${:.2} | revision {}",
                            r.supply as f64 / 100.0,
                            r.limit as f64 / 100.0,
                            r.revision
                        );
                    }
                    other => {
                        eprintln!("Verification failed: {other:?}");
                        std::process::exit(1)
                    }
                }
            }
            println!(
                "Verified signed snapshots ({mode}) with local test keys and teeVM CLI. No mainnet attestation."
            );
        }
        _ => panic!("expected simulate, verify or history"),
    }
}
fn call<T: CandidType + DeserializeOwned>(
    pic: &PocketIc,
    id: Principal,
    caller: Principal,
    method: &str,
    args: impl ArgumentEncoder,
) -> T {
    let bytes = pic
        .update_call(id, caller, method, encode_args(args).unwrap())
        .unwrap_or_else(|e| panic!("{method} rejected: {e:?}"));
    decode_one(&bytes).unwrap_or_else(|e| panic!("{method}: {e}"))
}
fn query(pic: &PocketIc, id: Principal, method: &str, args: impl ArgumentEncoder) -> u64 {
    decode_one(
        &pic.query_call(
            id,
            Principal::anonymous(),
            method,
            encode_args(args).unwrap(),
        )
        .unwrap(),
    )
    .unwrap()
}
fn install(pic: &PocketIc, id: Principal, name: &str, args: impl ArgumentEncoder) {
    pic.add_cycles(id, 10_000_000_000_000);
    let wasm = fs::read(format!("artifacts/reserve_{name}.wasm")).unwrap();
    pic.install_canister(id, wasm, encode_args(args).unwrap(), None);
    println!("Installed {name} {id}");
}

fn guest(statement: &Signed) -> std::process::Output {
    let mut child = Command::new(std::env::var("WASMTIME").unwrap())
        .args(["run", "-C", "cache=n", "artifacts/reserve-verifier.wasm"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&encode(statement))
        .unwrap();
    child.wait_with_output().unwrap()
}

fn certify(pic: &PocketIc, t: &Trust, operator: Principal, key: &SigningKey) -> Signed {
    let statement = call::<Result<Signed>>(pic, t.bank, operator, "statement", ()).unwrap();
    let mut bad = statement.clone();
    bad.signature[0] ^= 1;
    let rejected = guest(&bad);
    assert!(!rejected.status.success() && rejected.stdout.is_empty());
    let result = guest(&statement);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    // Local substitute for teeVM signing. The program itself only writes capacity.
    let proof = Signed::sign(result.stdout, key);
    let c = certificate(&proof, t, pic.get_time().as_nanos_since_unix_epoch()).unwrap();
    let bank: Statement = statement.open(&t.bank_key).unwrap();
    assert_eq!(c.limit, bank.cash - bank.restricted);
    call::<Result<()>>(pic, t.bank, operator, "publish", (proof.clone(),)).unwrap();
    proof
}
fn expect_reject<T: std::fmt::Debug>(r: Result<T>, why: &str) {
    assert_eq!(r.unwrap_err(), why);
    println!("Rejected: {why}")
}

fn simulate() {
    let bank_key = random_key();
    let issuer_key = random_key();
    let local_signer = random_key();
    fs::write("artifacts/bank.pub", bank_key.verifying_key().as_bytes()).unwrap();
    assert!(
        Command::new("bash")
            .arg("build-guest.sh")
            .status()
            .unwrap()
            .success()
    );
    let pic = PocketIc::new();
    // The scenario advances the simulated clock once to test expiry.
    pic.set_time((SystemTime::now() - Duration::from_secs(901)).into());
    let bank = pic.create_canister();
    let issuer = pic.create_canister();
    let user = pic.create_canister();
    let alice = Principal::self_authenticating(b"lab alice");
    let bob = Principal::self_authenticating(b"lab bob");
    let operator = Principal::self_authenticating(b"lab operator");
    let t = Trust {
        bank,
        issuer,
        bank_key: bank_key.verifying_key().to_bytes(),
        issuer_key: issuer_key.verifying_key().to_bytes(),
        verifier_key: local_signer.verifying_key().to_bytes(),
    };
    install(
        &pic,
        bank,
        "bank",
        (t.clone(), bank_key.to_bytes(), operator, user),
    );
    install(&pic, issuer, "issuer", (t.clone(), issuer_key.to_bytes()));
    install(&pic, user, "user", (t.clone(), alice));
    let report = || call::<Result<Report>>(&pic, user, bob, "verify_backing", ());
    let deposit =
        |amount: u64| call::<Result<Signed>>(&pic, user, alice, "deposit_fiat", (amount,)).unwrap();
    let mint = |ticket: Signed| call::<Result<u64>>(&pic, user, alice, "mint", (ticket,));
    let freeze =
        |cents: u64| call::<Result<()>>(&pic, bank, operator, "restrict", (cents,)).unwrap();
    let refresh = || certify(&pic, &t, operator, &local_signer);
    let supply = || query(&pic, issuer, "total_supply", ());
    let settle = |id: u64| call::<Result<()>>(&pic, issuer, bob, "settle", (id,));
    let payout = |amount: u64| call::<Result<u64>>(&pic, user, alice, "redeem", (amount,)).unwrap();

    expect_reject(
        call::<Result<Signed>>(&pic, bank, bob, "statement", ()),
        "bank operator only",
    );
    expect_reject(
        call::<Result<Signed>>(&pic, user, bob, "deposit_fiat", (10u64,)),
        "owner only",
    );
    expect_reject(
        call::<Result<()>>(&pic, bank, bob, "withdraw", (1u64, bob, 1u64)),
        "issuer only",
    );
    let first = deposit(100_000);
    assert_eq!(query(&pic, bank, "fiat_balance", (user,)), 150_000);
    expect_reject(mint(first.clone()), "awaiting reserve certificate");
    let proof = refresh();
    expect_reject(
        call::<Result<u64>>(&pic, issuer, bob, "mint", (first.clone(),)),
        "wrong beneficiary or amount",
    );
    let mut forged = first.clone();
    forged.message[0] ^= 1;
    expect_reject(mint(forged), "invalid signature");
    assert_eq!(mint(first.clone()).unwrap(), 100_000);
    expect_reject(mint(first), "deposit already minted");
    let initial = report().unwrap();
    assert!(initial.backed && initial.supply == 100_000 && initial.limit == 100_000);
    println!("After deposit and mint: {initial:?}");

    let snapshot = || Evidence {
        proof: call::<Result<Signed>>(&pic, bank, bob, "proof_of_reserves", ()).unwrap(),
        supply: call::<Result<Signed>>(&pic, issuer, bob, "supply_statement", ()).unwrap(),
    };
    let evidence = snapshot();
    let at = pic.get_time().as_nanos_since_unix_epoch();
    assert!(
        verify_backing(&evidence.proof, &evidence.supply, &t, at)
            .unwrap()
            .backed
    );
    save("artifacts/trust.json", &t);
    save("artifacts/initial.json", &evidence);
    let mut tampered = proof.clone();
    tampered.message[0] ^= 1;
    expect_reject(
        call::<Result<()>>(&pic, bank, bob, "publish", (tampered,)),
        "invalid signature",
    );
    let mut false_supply = evidence.supply.clone();
    false_supply.signature[0] ^= 1;
    assert!(verify_backing(&proof, &false_supply, &t, at).is_err());
    let mut wrong = t.clone();
    wrong.issuer = user;
    assert!(verify_backing(&proof, &evidence.supply, &wrong, at).is_err());
    assert!(verify_backing(&proof, &evidence.supply, &t, at + TTL).is_err());

    let second = deposit(50_000);
    freeze(40_000);
    expect_reject(
        call::<Result<()>>(&pic, bank, operator, "publish", (proof,)),
        "obsolete reserves",
    );
    refresh();
    expect_reject(mint(second.clone()), "mint cap exceeded");
    assert_eq!(supply(), 100_000);

    freeze(90_000);
    refresh();
    let short = report().unwrap();
    assert!(!short.backed && short.limit == 70_000);
    println!("After reserve freeze: {short:?}");
    let frozen = snapshot();
    save("artifacts/frozen.json", &frozen);
    expect_reject(
        verify_backing(
            &evidence.proof,
            &frozen.supply,
            &t,
            pic.get_time().as_nanos_since_unix_epoch(),
        ),
        "supply signed for a different certificate",
    );
    let id = payout(80_000);
    expect_reject(settle(id), "insufficient liquid reserves");
    freeze(10_000);
    refresh();
    let pending = report().unwrap();
    assert_eq!(pending.limit, 70_000);
    settle(id).unwrap();
    expect_reject(settle(id), "no pending payment");
    assert_eq!(query(&pic, bank, "fiat_balance", (user,)), 180_000);
    expect_reject(report(), "awaiting reserve certificate");
    refresh();
    pic.advance_time(Duration::from_secs(901));
    expect_reject(report(), "certificate outside validity window");
    expect_reject(mint(second.clone()), "certificate outside validity window");
    refresh();

    // Race two independent ingress messages for the very same receipt.
    let submit = || {
        pic.submit_call(user, alice, "mint", encode_args((second.clone(),)).unwrap())
            .unwrap()
    };
    let calls = [submit(), submit()];
    let results = calls.map(|id| decode_one::<Result<u64>>(&pic.await_call(id).unwrap()).unwrap());
    assert!(
        results.contains(&Ok(70_000)) && results.contains(&Err("deposit already minted".into()))
    );
    println!("Concurrent replay: {results:?}");
    call::<Result<()>>(&pic, user, alice, "transfer", (bob, 5000u64)).unwrap();
    assert_eq!(query(&pic, issuer, "balance_of", (bob,)), 5000);
    assert_eq!(query(&pic, issuer, "balance_of", (user,)), 65000);
    assert_eq!(supply(), 70_000);
    let last = report().unwrap();
    assert!(last.backed && last.limit == 70_000 && last.supply == 70_000);
    println!("Final simulated state: {last:?}");
    save("artifacts/evidence.json", &snapshot());
    save("artifacts/report.json", &[initial, short, last]);
    println!("PASS: three PocketIC canisters, real WASI guest, local test signatures");
}

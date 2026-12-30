use protocol::{Signed, decode, encode, evaluate};
use std::io::{self, Read, Write};

// Only the simulated bank's public key is embedded in the immutable guest.
const BANK_KEY: &[u8; 32] = include_bytes!(env!("RESERVE_BANK_PUBLIC_KEY"));

fn main() -> Result<(), String> {
    let mut bytes = Vec::new();
    io::stdin()
        .take(16385)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 16384 {
        return Err("oversize input".into());
    }
    let statement: Signed = decode(&bytes)?;
    let capacity = evaluate(&statement, BANK_KEY)?;
    io::stdout()
        .write_all(&encode(&capacity))
        .map_err(|e| e.to_string())
}

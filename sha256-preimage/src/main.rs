use sha2::{Digest, Sha256};
use std::io::{self, Read, Write};

fn main() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut hash = Sha256::new();
    let mut buffer = [0_u8; 8192];
    loop {
        let n = input.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }

    // teeVM signs stdout verbatim. Keep it to the 32 digest bytes.
    io::stdout().lock().write_all(&hash.finalize())
}

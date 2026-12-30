use alloy_primitives::{Address, B256, Bytes, Log, U256, address, b256, hex, keccak256};
use alloy_rlp::{Header, PayloadView, decode_exact};
use alloy_trie::{Nibbles, nodes::LeafNode, proof::verify_proof};

// Ethereum mainnet block 22,000,000. This hash is the trusted checkpoint.
const BLOCK_HASH: B256 = b256!("fc429da12e414c0e8348fd9bb760b1a118b4dcf73419f021d4ccc2c3b793e05c");
const TX_HASH: B256 = b256!("d9da541cc32819f6403eced218552b405534fe402fbe082bafacbfb58a0ade62");
const INDEX: u64 = 70;
const USDC: Address = address!("a0b86991c6218b36c1d19d4a2e9eb0ce3606eb48");
const FROM: Address = address!("3916bcd864c818185f417b8296c6cde0a508cf13");
const TO: Address = address!("1882b59d894055c87c18f89cdc5e5d86fff2f670");
const AMOUNT: u64 = 500_000_000; // 500 USDC, six decimal places

const HEADER: &str = include_str!("../proof/header.hex");
const TX_PROOF: &str = include_str!("../proof/transaction.hex");
const RECEIPT_PROOF: &str = include_str!("../proof/receipt.hex");

type Check<T> = Result<T, &'static str>;

fn fields(mut rlp: &[u8]) -> Check<Vec<&[u8]>> {
    match Header::decode_raw(&mut rlp) {
        Ok(PayloadView::List(items)) if rlp.is_empty() => Ok(items),
        _ => Err("expected one RLP list"),
    }
}

fn roots(header: &[u8]) -> Check<(B256, B256)> {
    if keccak256(header) != BLOCK_HASH {
        return Err("untrusted block header");
    }
    let h = fields(header)?;
    // The pinned header commits to both tries, in fields 4 and 5.
    let tx = decode_exact(h[4]).map_err(|_| "invalid transactions root")?;
    let receipts = decode_exact(h[5]).map_err(|_| "invalid receipts root")?;
    Ok((tx, receipts))
}

fn included(root: B256, index: u64, proof: &str) -> Check<Vec<u8>> {
    let nodes = proof
        .lines()
        .map(|line| {
            hex::decode(line)
                .map(Bytes::from)
                .map_err(|_| "invalid proof hex")
        })
        .collect::<Check<Vec<_>>>()?;
    let leaf: LeafNode =
        decode_exact(nodes.last().ok_or("missing proof")?).map_err(|_| "invalid leaf")?;
    let path = Nibbles::unpack(alloy_rlp::encode(index));
    verify_proof(root, path, Some(leaf.value.clone()), &nodes)
        .map_err(|_| "inclusion proof failed")?;
    Ok(leaf.value)
}

fn check_transfer(receipt: &[u8]) -> Check<()> {
    let payload = receipt
        .strip_prefix(&[2])
        .ok_or("expected a type-2 receipt")?;
    let parts = fields(payload)?;
    let [status, _, _, logs] = parts.as_slice() else {
        return Err("invalid receipt");
    };
    if decode_exact::<u8>(status) != Ok(1) {
        return Err("transaction failed");
    }
    let logs: Vec<Log> = decode_exact(logs).map_err(|_| "invalid event logs")?;
    let [log] = logs.as_slice() else {
        return Err("expected exactly one log");
    };
    let transfer = keccak256(b"Transfer(address,address,uint256)");
    if log.address != USDC || log.topics() != [transfer, FROM.into_word(), TO.into_word()] {
        return Err("wrong transfer event");
    }
    if log.data.data.as_ref() != U256::from(AMOUNT).to_be_bytes::<32>() {
        return Err("wrong USDC amount");
    }
    Ok(())
}

fn verify() -> Check<()> {
    let header = hex::decode(HEADER.trim()).map_err(|_| "invalid header hex")?;
    let (tx_root, receipt_root) = roots(&header)?;
    // Receipts do not contain the transaction hash. Prove both at the same index.
    let tx = included(tx_root, INDEX, TX_PROOF)?;
    if keccak256(&tx) != TX_HASH || tx.first() != Some(&2) {
        return Err("wrong transaction");
    }
    let receipt = included(receipt_root, INDEX, RECEIPT_PROOF)?;
    check_transfer(&receipt)
}

fn main() -> Check<()> {
    verify()?;
    println!("Verified {} USDC from {FROM} to {TO}", AMOUNT / 1_000_000);
    println!("Ethereum block 22000000, index {INDEX}, transaction {TX_HASH}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_transfer() {
        verify().unwrap();
    }

    #[test]
    fn rejects_changed_header() {
        let mut header = hex::decode(HEADER.trim()).unwrap();
        header[10] ^= 1;
        assert!(roots(&header).is_err());
    }

    #[test]
    fn rejects_wrong_index_and_tampered_nodes() {
        let (tx, receipt) = roots(&hex::decode(HEADER.trim()).unwrap()).unwrap();
        for (root, proof) in [(tx, TX_PROOF), (receipt, RECEIPT_PROOF)] {
            assert!(included(root, INDEX + 1, proof).is_err());
            let mut changed = proof.trim().to_owned();
            let last = changed.pop().unwrap();
            changed.push(if last == '0' { '1' } else { '0' });
            assert_eq!(
                included(root, INDEX, &changed),
                Err("inclusion proof failed")
            );
        }
    }

    #[test]
    fn rejects_wrong_amount_even_when_decoding_log_alone() {
        let (_, root) = roots(&hex::decode(HEADER.trim()).unwrap()).unwrap();
        let mut receipt = included(root, INDEX, RECEIPT_PROOF).unwrap();
        *receipt.last_mut().unwrap() ^= 1;
        assert_eq!(check_transfer(&receipt), Err("wrong USDC amount"));
    }
}

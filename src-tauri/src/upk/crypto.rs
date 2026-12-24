/*
 * velocityrl
 * Copyright (c) 2026 bits (https://github.com/bitsfdb/velocityrl)
 * 
 * Licensed under the GNU General Public License v3.0.
 * unauthorized rebranding or stripping of this copyright notice is strictly prohibited.
 */
use aes::Aes256;
use aes::cipher::generic_array::GenericArray;
use aes::cipher::KeyInit;

fn i32_le(buf: &[u8], off: usize) -> Option<i32> {
    buf.get(off..off + 4)
        .and_then(|b| <[u8; 4]>::try_from(b).ok())
        .map(i32::from_le_bytes)
}

fn i64_le(buf: &[u8], off: usize) -> Option<i64> {
    buf.get(off..off + 8)
        .and_then(|b| <[u8; 8]>::try_from(b).ok())
        .map(i64::from_le_bytes)
}

pub fn decrypt_ecb(key: &[u8; 32], data: &[u8]) -> Vec<u8> {
    use aes::cipher::BlockDecrypt;
    let cipher = Aes256::new(GenericArray::from_slice(key));
    let mut buf = data.to_vec();
    for chunk in buf.chunks_exact_mut(16) {
        let block = GenericArray::from_mut_slice(chunk);
        cipher.decrypt_block(block);
    }
    buf
}

pub fn encrypt_ecb(key: &[u8; 32], data: &[u8]) -> Vec<u8> {
    use aes::cipher::BlockEncrypt;
    let cipher = Aes256::new(GenericArray::from_slice(key));
    let mut buf = data.to_vec();
    let pad = (16 - buf.len() % 16) % 16;
    buf.extend(std::iter::repeat(0u8).take(pad));
    for chunk in buf.chunks_exact_mut(16) {
        let block = GenericArray::from_mut_slice(chunk);
        cipher.encrypt_block(block);
    }
    buf
}

pub fn load_keys(keys_txt: &str) -> Vec<[u8; 32]> {
    use base64::Engine;
    let engine = base64::engine::general_purpose::STANDARD;
    keys_txt
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let bytes = engine.decode(line).ok()?;
            if bytes.len() == 32 {
                let mut arr = [0u8; 32];
                arr.copy_from_slice(&bytes);
                Some(arr)
            } else {
                None
            }
        })
        .collect()
}

pub fn load_keys_map(json: &str) -> std::collections::HashMap<String, [u8; 32]> {
    use base64::Engine;
    let engine = base64::engine::general_purpose::STANDARD;
    let map: std::collections::HashMap<String, String> =
        serde_json::from_str(json).unwrap_or_default();
    map.into_iter()
        .filter_map(|(k, v)| {
            let bytes = engine.decode(&v).ok()?;
            if bytes.len() == 32 {
                let mut arr = [0u8; 32];
                arr.copy_from_slice(&bytes);
                Some((k, arr))
            } else {
                None
            }
        })
        .collect()
}

pub fn find_valid_key(
    encrypted_block: &[u8],
    depends_offset: i32,
    chunks_offset: i32,
    keys: &[[u8; 32]],
) -> Option<[u8; 32]> {

    let block_start = (chunks_offset as usize) & !15;
    let block_end = block_start + 32;
    if block_end > encrypted_block.len() {
        return None;
    }
    let probe = &encrypted_block[block_start..block_end];

    for &key in keys {
        let decrypted = decrypt_ecb(&key, probe);
        let inner = (chunks_offset as usize) % 16;
        let Some(chunk_count) = i32_le(&decrypted, inner) else {
            continue;
        };
        let Some(unc_off) = i64_le(&decrypted, inner + 4) else {
            continue;
        };

        if chunk_count >= 1 && chunk_count <= 65_536 && unc_off == depends_offset as i64 {
            return Some(key);
        }
    }
    None
}

pub fn find_valid_key_relaxed(
    encrypted_block: &[u8],
    chunks_offset: i32,
    keys: &[[u8; 32]],
) -> Option<[u8; 32]> {
    let block_start = (chunks_offset as usize) & !15;
    let block_end = block_start + 32;
    if block_end > encrypted_block.len() {
        return None;
    }
    let probe = &encrypted_block[block_start..block_end];

    for &key in keys {
        let decrypted = decrypt_ecb(&key, probe);
        let inner = (chunks_offset as usize) % 16;
        let Some(chunk_count) = i32_le(&decrypted, inner) else {
            continue;
        };
        if chunk_count >= 1 && chunk_count <= 256 {
            return Some(key);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // Fixed vectors, checked against an independent implementation (OpenSSL). They must never change:
    // files encrypted by one version of the app have to be read by the next one.
    const ENCRYPTED_48: &str = "ae5bf9ddaad53f23deb4efae9db72462c6e8b0d060f9d45d8e1247da4ab53f5020561f706e58c3608ff892631b6a6ac8";
    const ENCRYPTED_20_PADDED: &str = "ae5bf9ddaad53f23deb4efae9db724629e0691a16cbc430e26c4bb54dad010d4";

    fn key() -> [u8; 32] {
        std::array::from_fn(|i| i as u8)
    }

    fn plain(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i * 7 + 3) as u8).collect()
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn aes256_matches_the_fips_197_vector() {
        let block: Vec<u8> = (0..16).map(|i| i * 0x11).collect();
        let encrypted = encrypt_ecb(&key(), &block);
        assert_eq!(hex(&encrypted), "8ea2b7ca516745bfeafc49904b496089");
        assert_eq!(decrypt_ecb(&key(), &encrypted), block);
    }

    #[test]
    fn encrypt_and_decrypt_give_fixed_bytes() {
        let encrypted = encrypt_ecb(&key(), &plain(48));
        assert_eq!(hex(&encrypted), ENCRYPTED_48);
        assert_eq!(decrypt_ecb(&key(), &encrypted), plain(48));
        assert!(encrypt_ecb(&key(), &[]).is_empty());
        assert!(decrypt_ecb(&key(), &[]).is_empty());
    }

    #[test]
    fn encrypt_pads_the_last_block_with_zeros() {
        let encrypted = encrypt_ecb(&key(), &plain(20));
        assert_eq!(hex(&encrypted), ENCRYPTED_20_PADDED);
        let mut padded = plain(20);
        padded.resize(32, 0);
        assert_eq!(decrypt_ecb(&key(), &encrypted), padded);
    }

    #[test]
    fn decrypt_leaves_an_incomplete_last_block_untouched() {
        let mut data = encrypt_ecb(&key(), &plain(16));
        data.extend_from_slice(&[1, 2, 3, 4, 5]);
        let decrypted = decrypt_ecb(&key(), &data);
        assert_eq!(&decrypted[..16], &plain(16)[..]);
        assert_eq!(&decrypted[16..], &[1, 2, 3, 4, 5]);
    }

    #[test]
    fn many_blocks_match_single_blocks() {
        let data = plain(16 * 67);
        let one_by_one: Vec<u8> = data.chunks(16).flat_map(|b| encrypt_ecb(&key(), b)).collect();
        assert_eq!(encrypt_ecb(&key(), &data), one_by_one);
        assert_eq!(decrypt_ecb(&key(), &one_by_one), data);
    }
}

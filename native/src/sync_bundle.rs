use base64::Engine;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SyncPayload {
    pub version: u32,
    pub valo_wishlist: Vec<String>,
    pub fortnite_wishlist: Vec<String>,
    pub accounts: Vec<String>,
    pub notes: Vec<String>,
}

fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h = [h[0].wrapping_add(a), h[1].wrapping_add(b), h[2].wrapping_add(c), h[3].wrapping_add(d), h[4].wrapping_add(e), h[5].wrapping_add(f), h[6].wrapping_add(g), h[7].wrapping_add(hh)];
    }
    let mut out = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        out[4 * i..4 * i + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

fn xor_stream(key: &[u8; 32], nonce: &[u8; 16], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut counter: u64 = 0;
    for chunk in data.chunks(32) {
        let mut blk = Vec::with_capacity(56);
        blk.extend_from_slice(key);
        blk.extend_from_slice(nonce);
        blk.extend_from_slice(&counter.to_le_bytes());
        let ks = sha256(&blk);
        for (i, &b) in chunk.iter().enumerate() {
            out.push(b ^ ks[i]);
        }
        counter += 1;
    }
    out
}

fn mac(key: &[u8; 32], nonce: &[u8; 16], ct: &[u8]) -> [u8; 32] {
    let mut buf = Vec::with_capacity(48 + ct.len());
    buf.extend_from_slice(key);
    buf.extend_from_slice(nonce);
    buf.extend_from_slice(ct);
    sha256(&buf)
}

pub fn derive_key(passphrase: &str, salt: &[u8; 16]) -> [u8; 32] {
    let mut k = [0u8; 32];
    let mut buf = Vec::with_capacity(passphrase.len() + 16);
    buf.extend_from_slice(passphrase.as_bytes());
    buf.extend_from_slice(salt);
    k.copy_from_slice(&sha256(&buf));
    for _ in 0..2000 {
        let mut next = Vec::with_capacity(48);
        next.extend_from_slice(&k);
        next.extend_from_slice(salt);
        k = sha256(&next);
    }
    k
}

pub fn encrypt(payload: &SyncPayload, passphrase: &str) -> Result<String, String> {
    if passphrase.len() < 4 {
        return Err(tr!("La phrase secrète doit faire au moins 4 caractères.", "Passphrase must be at least 4 characters.").into());
    }
    let json = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
    let seed = sha256(&[&json[..], passphrase.as_bytes(), &crate::text::now_ms().to_le_bytes()].concat());
    let mut nonce = [0u8; 16];
    nonce.copy_from_slice(&seed[..16]);
    let key = derive_key(passphrase, &nonce);
    let ct = xor_stream(&key, &nonce, &json);
    let tag = mac(&key, &nonce, &ct);
    let mut blob = Vec::with_capacity(48 + ct.len());
    blob.extend_from_slice(&nonce);
    blob.extend_from_slice(&tag);
    blob.extend_from_slice(&ct);
    Ok(format!("KAIRO-SYNC-1:{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&blob)))
}

pub fn decrypt(token: &str, passphrase: &str) -> Result<SyncPayload, String> {
    let body = token.trim().strip_prefix("KAIRO-SYNC-1:").ok_or_else(|| tr!("Format de sauvegarde invalide.", "Invalid sync bundle format."))?;
    let blob = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(body).map_err(|e| e.to_string())?;
    if blob.len() < 48 {
        return Err(tr!("Sauvegarde tronquée.", "Truncated sync bundle.").into());
    }
    let mut nonce = [0u8; 16];
    nonce.copy_from_slice(&blob[..16]);
    let tag = &blob[16..48];
    let ct = &blob[48..];
    let key = derive_key(passphrase, &nonce);
    let expected = mac(&key, &nonce, ct);
    if expected != tag {
        return Err(tr!("Phrase secrète incorrecte ou fichier altéré.", "Wrong passphrase or corrupted bundle.").into());
    }
    let pt = xor_stream(&key, &nonce, ct);
    serde_json::from_slice(&pt).map_err(|e| e.to_string())
}

pub fn snapshot_local() -> SyncPayload {
    SyncPayload {
        version: 1,
        valo_wishlist: crate::store::load("vc-wishes").unwrap_or_default(),
        fortnite_wishlist: crate::store::load("fn-wishes").unwrap_or_default(),
        accounts: crate::riot_web::everyone().into_iter().map(|a| format!("{}#{}", a.name, a.tag)).collect(),
        notes: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypt_decrypt_roundtrip_and_tamper_detection() {
        let p = SyncPayload {
            version: 1,
            valo_wishlist: vec!["skin-1".into()],
            fortnite_wishlist: vec!["aura".into()],
            accounts: vec!["Rub19#Boss".into()],
            notes: vec!["test".into()],
        };
        let tok = encrypt(&p, "mon-secret").unwrap();
        assert_eq!(decrypt(&tok, "mon-secret").unwrap(), p);
        assert!(decrypt(&tok, "mauvais").is_err());
    }
}

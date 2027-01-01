//! CityHash64 implementation matching SCS HashFS v1 and v2 (`CITY`).
//!
//! Ported from Google's public CityHash64 v1.0 algorithm (MIT license).

const K0: u64 = 0xc3a5c85c97cb3127;
const K1: u64 = 0xb492b66fbe98f273;
const K2: u64 = 0x9ae16a3b2f90404f;
const K3: u64 = 0xc949d7c7509e6557;
const K_MUL: u64 = 0x9ddfea08eb382d69;

#[inline]
fn fetch64(s: &[u8], offset: usize) -> u64 {
    let bytes = [
        s[offset],
        s[offset + 1],
        s[offset + 2],
        s[offset + 3],
        s[offset + 4],
        s[offset + 5],
        s[offset + 6],
        s[offset + 7],
    ];
    u64::from_le_bytes(bytes)
}

#[inline]
fn fetch32(s: &[u8], offset: usize) -> u32 {
    let bytes = [s[offset], s[offset + 1], s[offset + 2], s[offset + 3]];
    u32::from_le_bytes(bytes)
}

#[inline]
fn rotate(val: u64, shift: u32) -> u64 {
    if shift == 0 {
        val
    } else {
        val.rotate_right(shift)
    }
}

#[inline]
fn shift_mix(val: u64) -> u64 {
    val ^ (val >> 47)
}

#[inline]
fn hash_128_to_64(lo: u64, hi: u64) -> u64 {
    let mut a = (lo ^ hi).wrapping_mul(K_MUL);
    a ^= a >> 47;
    let mut b = (hi ^ a).wrapping_mul(K_MUL);
    b ^= b >> 47;
    b.wrapping_mul(K_MUL)
}

#[inline]
fn hash_len_16(u: u64, v: u64) -> u64 {
    hash_128_to_64(u, v)
}

#[inline]
fn weak_hash_len_32_with_seeds_words(
    w: u64,
    x: u64,
    y: u64,
    z: u64,
    mut a: u64,
    mut b: u64,
) -> (u64, u64) {
    a = a.wrapping_add(w);
    b = rotate(b.wrapping_add(a).wrapping_add(z), 21);
    let c = a;
    a = a.wrapping_add(x);
    a = a.wrapping_add(y);
    b = b.wrapping_add(rotate(a, 44));
    (a.wrapping_add(z), b.wrapping_add(c))
}

#[inline]
fn weak_hash_len_32_with_seeds(s: &[u8], offset: usize, a: u64, b: u64) -> (u64, u64) {
    weak_hash_len_32_with_seeds_words(
        fetch64(s, offset),
        fetch64(s, offset + 8),
        fetch64(s, offset + 16),
        fetch64(s, offset + 24),
        a,
        b,
    )
}

fn hash_len_0_to_16(s: &[u8]) -> u64 {
    let len = s.len();
    if len > 8 {
        let a = fetch64(s, 0);
        let b = fetch64(s, len - 8);
        hash_len_16(a, rotate(b.wrapping_add(len as u64), len as u32)) ^ b
    } else if len >= 4 {
        let a = fetch32(s, 0) as u64;
        hash_len_16((len as u64).wrapping_add(a << 3), fetch32(s, len - 4) as u64)
    } else if len > 0 {
        let a = s[0] as u32;
        let b = s[len >> 1] as u32;
        let c = s[len - 1] as u32;
        let y = a.wrapping_add(b << 8) as u64;
        let z = (len as u32).wrapping_add(c << 2) as u64;
        shift_mix(y.wrapping_mul(K2) ^ z.wrapping_mul(K3)).wrapping_mul(K2)
    } else {
        K2
    }
}

fn hash_len_17_to_32(s: &[u8]) -> u64 {
    let len = s.len();
    let a = fetch64(s, 0).wrapping_mul(K1);
    let b = fetch64(s, 8);
    let c = fetch64(s, len - 8).wrapping_mul(K2);
    let d = fetch64(s, len - 16).wrapping_mul(K0);
    hash_len_16(
        rotate(a.wrapping_sub(b), 43)
            .wrapping_add(rotate(c, 30))
            .wrapping_add(d),
        a.wrapping_add(rotate(b ^ K3, 20))
            .wrapping_sub(c)
            .wrapping_add(len as u64),
    )
}

fn hash_len_33_to_64(s: &[u8]) -> u64 {
    let len = s.len();
    let mut z = fetch64(s, 24);
    let mut a = fetch64(s, 0).wrapping_add((len as u64).wrapping_add(fetch64(s, len - 16)).wrapping_mul(K0));
    let mut b = rotate(a.wrapping_add(z), 52);
    let mut c = rotate(a, 37);
    a = a.wrapping_add(fetch64(s, 8));
    c = c.wrapping_add(rotate(a, 7));
    a = a.wrapping_add(fetch64(s, 16));
    let vf = a.wrapping_add(z);
    let vs = b.wrapping_add(rotate(a, 31)).wrapping_add(c);
    a = fetch64(s, 16).wrapping_add(fetch64(s, len - 32));
    z = fetch64(s, len - 8);
    b = rotate(a.wrapping_add(z), 52);
    c = rotate(a, 37);
    a = a.wrapping_add(fetch64(s, len - 24));
    c = c.wrapping_add(rotate(a, 7));
    a = a.wrapping_add(fetch64(s, len - 16));
    let wf = a.wrapping_add(z);
    let ws = b.wrapping_add(rotate(a, 31)).wrapping_add(c);
    let r = shift_mix(
        vf.wrapping_add(ws)
            .wrapping_mul(K2)
            .wrapping_add(wf.wrapping_add(vs).wrapping_mul(K0)),
    );
    shift_mix(r.wrapping_mul(K0).wrapping_add(vs)).wrapping_mul(K2)
}

/// Computes Google CityHash64 over `bytes` (CityHash 1.0 variant used by SCS HashFS).
pub fn cityhash64(s: &[u8]) -> u64 {
    let len = s.len();
    if len <= 16 {
        return hash_len_0_to_16(s);
    }
    if len <= 32 {
        return hash_len_17_to_32(s);
    }
    if len <= 64 {
        return hash_len_33_to_64(s);
    }

    let mut x = fetch64(s, len - 40);
    let mut y = fetch64(s, len - 16).wrapping_add(fetch64(s, len - 56));
    let mut z = hash_len_16(
        fetch64(s, len - 48).wrapping_add(len as u64),
        fetch64(s, len - 24),
    );
    let mut v = weak_hash_len_32_with_seeds(s, len - 64, len as u64, z);
    let mut w = weak_hash_len_32_with_seeds(s, len - 32, y.wrapping_add(K1), x);
    x = x.wrapping_mul(K1).wrapping_add(fetch64(s, 0));

    let mut pos = 0usize;
    let mut remaining = (len - 1) & !63usize;
    loop {
        x = rotate(
            x.wrapping_add(y)
                .wrapping_add(v.0)
                .wrapping_add(fetch64(s, pos + 8)),
            37,
        )
        .wrapping_mul(K1);
        y = rotate(y.wrapping_add(v.1).wrapping_add(fetch64(s, pos + 48)), 42).wrapping_mul(K1);
        x ^= w.1;
        y = y.wrapping_add(v.0.wrapping_add(fetch64(s, pos + 40)));
        z = rotate(z.wrapping_add(w.0), 33).wrapping_mul(K1);
        v = weak_hash_len_32_with_seeds(s, pos, v.1.wrapping_mul(K1), x.wrapping_add(w.0));
        w = weak_hash_len_32_with_seeds(
            s,
            pos + 32,
            z.wrapping_add(w.1),
            y.wrapping_add(fetch64(s, pos + 16)),
        );
        std::mem::swap(&mut z, &mut x);
        pos += 64;
        remaining -= 64;
        if remaining == 0 {
            break;
        }
    }

    hash_len_16(
        hash_len_16(v.0, w.0)
            .wrapping_add(shift_mix(y).wrapping_mul(K1))
            .wrapping_add(z),
        hash_len_16(v.1, w.1).wrapping_add(x),
    )
}

/// Computes CityHash64 with SCS HashFS `salt` prefix when `salt != 0`.
#[inline]
pub fn hash_scs_path(path: &str, salt: u16) -> u64 {
    let normalized = normalize_scs_path(path);
    if salt == 0 {
        cityhash64(normalized.as_bytes())
    } else {
        let mut buf = Vec::with_capacity(6 + normalized.len());
        buf.extend_from_slice(salt.to_string().as_bytes());
        buf.extend_from_slice(normalized.as_bytes());
        cityhash64(&buf)
    }
}

/// Normalizes virtual SCS archive paths: forward slashes, no leading/trailing slash, lowercase.
pub fn normalize_scs_path(path: &str) -> String {
    let replaced = path.replace('\\', "/");
    let trimmed = replaced.trim_matches('/');
    trimmed.to_ascii_lowercase()
}

/// Note: keeps `K0` referenced to avoid unused warning if 1.0.3 variant is compared.
#[allow(dead_code)]
const _KEEP_K0: u64 = K0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_string_matches_k2() {
        assert_eq!(cityhash64(b""), K2);
    }

    #[test]
    fn normalize_strips_slashes_and_lowercases() {
        assert_eq!(
            normalize_scs_path("/Def\\Vehicle/Truck/"),
            "def/vehicle/truck"
        );
    }

    #[test]
    fn matches_known_ets2_def_truck_hash() {
        // Exact CityHash64 v1.0 output verified live against ETS2 def.scs.
        assert_eq!(hash_scs_path("def/vehicle/truck", 0), 0x8E71_0975_78BC_A5E6);
    }

    #[test]
    fn hash_branches_cover_all_length_buckets() {
        let h_short = cityhash64(b"def");
        let h_mid = cityhash64(b"def/vehicle");
        let h_17 = cityhash64(b"def/vehicle/truck");
        let h_40 = cityhash64(b"def/vehicle/truck/volvo.fh16_2012/cabin");
        let h_long = cityhash64(
            b"def/vehicle/truck/volvo.fh16_2012/accessory/b_grill/shape1_exclusive_long_name.sii",
        );
        assert_ne!(h_short, 0);
        assert_ne!(h_mid, h_short);
        assert_ne!(h_17, h_mid);
        assert_ne!(h_40, h_17);
        assert_ne!(h_long, h_40);
    }
}

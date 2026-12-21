//! Tensor element conversion for npud buffers: the QNN types the contract
//! lists, quantised ones with real = scale * (q + offset).

use super::wire::*;
use crate::error::EngineError;

fn size(dtype: u32) -> Option<usize> {
    Some(match dtype {
        DT_F32 | DT_I32 | DT_U32 => 4,
        DT_I64 => 8,
        DT_F16 | DT_UFX16 => 2,
        DT_UFX8 | DT_SFX8 => 1,
        _ => return None,
    })
}

fn unsupported(dtype: u32) -> EngineError {
    EngineError::Failed(format!("npud tensor type {dtype:#06x} is not handled"))
}

fn quantise(v: f32, scale: f32, offset: i32, lo: f32, hi: f32) -> f32 {
    (v / scale - offset as f32).round().clamp(lo, hi)
}

pub fn encode(
    dtype: u32,
    scale: f32,
    offset: i32,
    v: &[f32],
    out: &mut [u8],
) -> Result<(), EngineError> {
    let sz = size(dtype).ok_or_else(|| unsupported(dtype))?;
    if out.len() < v.len() * sz {
        return Err(EngineError::Failed(
            "npud buffer smaller than the tensor".into(),
        ));
    }
    // FLOAT_32, what the PP-OCRv6 binaries take: one copy (the phone and
    // the tensor are both little-endian).
    if dtype == DT_F32 && cfg!(target_endian = "little") {
        // SAFETY: f32 has no padding and any byte pattern is a valid u8.
        let bytes = unsafe { std::slice::from_raw_parts(v.as_ptr().cast::<u8>(), v.len() * 4) };
        out[..bytes.len()].copy_from_slice(bytes);
        return Ok(());
    }
    for (i, &x) in v.iter().enumerate() {
        let o = &mut out[i * sz..(i + 1) * sz];
        match dtype {
            DT_F32 => o.copy_from_slice(&x.to_le_bytes()),
            DT_F16 => o.copy_from_slice(&f32_to_f16(x).to_le_bytes()),
            DT_I32 => o.copy_from_slice(&(x.round() as i32).to_le_bytes()),
            DT_U32 => o.copy_from_slice(&(x.round().max(0.0) as u32).to_le_bytes()),
            DT_I64 => o.copy_from_slice(&(x.round() as i64).to_le_bytes()),
            DT_UFX8 => o[0] = quantise(x, scale, offset, 0.0, 255.0) as u8,
            DT_SFX8 => o[0] = quantise(x, scale, offset, -128.0, 127.0) as i8 as u8,
            DT_UFX16 => {
                o.copy_from_slice(&(quantise(x, scale, offset, 0.0, 65535.0) as u16).to_le_bytes())
            }
            _ => return Err(unsupported(dtype)),
        }
    }
    Ok(())
}

/// Real values as f32, with FLOAT_32 read in one pass.
pub fn decode_f32(dtype: u32, scale: f32, offset: i32, b: &[u8]) -> Result<Vec<f32>, EngineError> {
    if dtype == DT_F32 {
        return Ok(b
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect());
    }
    Ok(decode(dtype, scale, offset, b)?
        .into_iter()
        .map(|v| v as f32)
        .collect())
}

/// Class indices, with INT_64 and INT_32 read in one pass.
pub fn decode_i64(dtype: u32, scale: f32, offset: i32, b: &[u8]) -> Result<Vec<i64>, EngineError> {
    match dtype {
        DT_I64 => Ok(b
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| i64::from_le_bytes(*c))
            .collect()),
        DT_I32 => Ok(b
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| i32::from_le_bytes(*c) as i64)
            .collect()),
        _ => Ok(decode(dtype, scale, offset, b)?
            .into_iter()
            .map(|v| v.round() as i64)
            .collect()),
    }
}

pub fn decode(dtype: u32, scale: f32, offset: i32, b: &[u8]) -> Result<Vec<f64>, EngineError> {
    let sz = size(dtype).ok_or_else(|| unsupported(dtype))?;
    let deq = |q: f64| scale as f64 * (q + offset as f64);
    Ok(b.chunks_exact(sz)
        .map(|c| match dtype {
            DT_F32 => f32::from_le_bytes(c.try_into().unwrap()) as f64,
            DT_F16 => f16_to_f32(u16::from_le_bytes(c.try_into().unwrap())) as f64,
            DT_I32 => i32::from_le_bytes(c.try_into().unwrap()) as f64,
            DT_U32 => u32::from_le_bytes(c.try_into().unwrap()) as f64,
            DT_I64 => i64::from_le_bytes(c.try_into().unwrap()) as f64,
            DT_UFX8 => deq(c[0] as f64),
            DT_SFX8 => deq(c[0] as i8 as f64),
            DT_UFX16 => deq(u16::from_le_bytes(c.try_into().unwrap()) as f64),
            _ => 0.0,
        })
        .collect())
}

pub fn f32_to_f16(x: f32) -> u16 {
    let b = x.to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let exp = ((b >> 23) & 0xff) as i32;
    let man = b & 0x7f_ffff;
    if exp == 0xff {
        return sign | 0x7c00 | if man != 0 { 0x200 } else { 0 };
    }
    let e = exp - 127 + 15;
    if e >= 0x1f {
        return sign | 0x7c00;
    }
    if e <= 0 {
        if e < -10 {
            return sign;
        }
        let m = (man | 0x80_0000) >> (1 - e);
        return sign | ((m + 0x1000) >> 13) as u16;
    }
    let h = sign as u32 | ((e as u32) << 10) | (man >> 13);
    // Round to nearest (carry into the exponent is correct).
    (h + ((man >> 12) & 1)) as u16
}

pub fn f16_to_f32(h: u16) -> f32 {
    let sign = ((h & 0x8000) as u32) << 16;
    let exp = ((h >> 10) & 0x1f) as u32;
    let man = (h & 0x3ff) as u32;
    let bits = match (exp, man) {
        (0, 0) => sign,
        (0, m) => {
            let mut e = 127 - 15 + 1;
            let mut m = m;
            while m & 0x400 == 0 {
                m <<= 1;
                e -= 1;
            }
            sign | (e << 23) | ((m & 0x3ff) << 13)
        }
        (0x1f, m) => sign | 0x7f80_0000 | (m << 13),
        (e, m) => sign | ((e + 127 - 15) << 23) | (m << 13),
    };
    f32::from_bits(bits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantised_round_trip() {
        // a16w8-style input: scale 1/1000, offset -32768.
        let (scale, offset) = (0.001f32, -32768);
        let v = [-2.1f32, 0.0, 1.5];
        let mut b = vec![0u8; 6];
        encode(DT_UFX16, scale, offset, &v, &mut b).unwrap();
        let back = decode(DT_UFX16, scale, offset, &b).unwrap();
        for (a, b) in v.iter().zip(back) {
            assert!((*a as f64 - b).abs() < 0.001);
        }
    }

    #[test]
    fn fast_paths_match_the_general_ones() {
        let v = [1.5f32, -0.25, 3.0e-5];
        let mut b = vec![0u8; 12];
        encode(DT_F32, 0.0, 0, &v, &mut b).unwrap();
        assert_eq!(decode_f32(DT_F32, 0.0, 0, &b).unwrap(), v);
        let mut i = vec![0u8; 16];
        encode(DT_I64, 0.0, 0, &[7.0, 18709.0], &mut i).unwrap();
        assert_eq!(decode_i64(DT_I64, 0.0, 0, &i).unwrap(), [7, 18709]);
        let mut q = vec![0u8; 2];
        encode(DT_UFX8, 0.5, 0, &[1.0, 2.0], &mut q).unwrap();
        assert_eq!(decode_i64(DT_UFX8, 0.5, 0, &q).unwrap(), [1, 2]);
    }

    #[test]
    fn half_floats() {
        for x in [0.0f32, 1.0, -2.5, 0.000_06, 65504.0] {
            let y = f16_to_f32(f32_to_f16(x));
            assert!((x - y).abs() <= x.abs() * 1e-3, "{x} -> {y}");
        }
    }

    #[test]
    fn indices_as_int32_and_int64() {
        let mut b = vec![0u8; 8];
        encode(DT_I32, 0.0, 0, &[7.0, 18709.0], &mut b).unwrap();
        assert_eq!(decode(DT_I32, 0.0, 0, &b).unwrap(), [7.0, 18709.0]);
        let mut b = vec![0u8; 8];
        encode(DT_I64, 0.0, 0, &[3.0], &mut b).unwrap();
        assert_eq!(decode(DT_I64, 0.0, 0, &b).unwrap(), [3.0]);
    }
}

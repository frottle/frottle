//! Low-precision float formats and numeric helpers.
//!
//! These provide the sub-32-bit ML formats (`f16`, `bf16`, `fp8` e4m3fn) that
//! are missing from many minimal compilers, plus `erf`/`erfc` for exact GELU
//! activations.

/// Convert IEEE 754 binary16 bits to an f32.
pub fn f16_to_f32(bits: u16) -> f32 {
    let sign = ((bits >> 15) & 1) as u32;
    let exp = ((bits >> 10) & 0x1F) as i32;
    let frac = (bits & 0x3FF) as u32;
    let out = if exp == 0 {
        if frac == 0 {
            sign << 31
        } else {
            let mut e = -14i32;
            let mut m = frac;
            while (m & 0x400) == 0 {
                m <<= 1;
                e -= 1;
            }
            m &= 0x3FF;
            (sign << 31) | (((e + 127) as u32) << 23) | (m << 13)
        }
    } else if exp == 31 {
        if frac == 0 {
            (sign << 31) | 0x7F80_0000
        } else {
            (sign << 31) | 0x7FC0_0000 | (frac << 13)
        }
    } else {
        (sign << 31) | (((exp - 15 + 127) as u32) << 23) | (frac << 13)
    };
    f32::from_bits(out)
}

/// Convert an f32 to IEEE 754 binary16 bits (round-to-nearest-even).
pub fn f32_to_f16_bits(x: f32) -> u16 {
    let bits = x.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xFF) as i32;
    let frac = bits & 0x7F_FFFF;
    if exp == 255 {
        return sign | 0x7C00 | if frac != 0 { 0x0200 } else { 0 };
    }
    let unbiased = exp - 127;
    if unbiased > 15 {
        return sign | 0x7C00;
    }
    if unbiased < -24 {
        return sign;
    }
    if unbiased < -14 {
        let shift = (-14 - unbiased) as u32;
        let mant = ((0x80_0000 | frac) >> (13 + shift)) as u16;
        return sign | mant;
    }
    let half_exp = (unbiased + 15) as u16;
    let half_frac = (frac >> 13) as u16;
    let rem = frac & 0x1FFF;
    let mut out = sign | (half_exp << 10) | half_frac;
    if rem > 0x1000 || (rem == 0x1000 && (half_frac & 1) == 1) {
        out = out.wrapping_add(1);
    }
    out
}

pub fn bf16_to_f32(bits: u16) -> f32 {
    f32::from_bits((bits as u32) << 16)
}

pub fn f32_to_bf16_bits(x: f32) -> u16 {
    let bits = x.to_bits();
    if x.is_nan() {
        return ((bits >> 16) as u16) | 0x0040;
    }
    let rounding_bias = 0x7FFF + ((bits >> 16) & 1);
    ((bits.wrapping_add(rounding_bias)) >> 16) as u16
}

/// Convert an FP8 E4M3FN bit pattern to f32.
pub fn fp8_to_f32(bits: u8) -> f32 {
    let sign = ((bits >> 7) & 1) as u32;
    let exp = ((bits >> 3) & 0xF) as i32;
    let frac = (bits & 0x7) as u32;
    let out = if exp == 0 {
        if frac == 0 {
            sign << 31
        } else {
            let mut e = -6i32;
            let mut m = frac;
            while (m & 0x8) == 0 {
                m <<= 1;
                e -= 1;
            }
            m &= 0x7;
            (sign << 31) | (((e + 127) as u32) << 23) | (m << 20)
        }
    } else if exp == 15 && frac == 7 {
        (sign << 31) | 0x7FC0_0000
    } else {
        (sign << 31) | (((exp - 7 + 127) as u32) << 23) | (frac << 20)
    };
    f32::from_bits(out)
}

/// Convert an f32 to FP8 E4M3FN bits (max finite 448, NaN 0x7F).
pub fn f32_to_fp8_bits(x: f32) -> u8 {
    if x.is_nan() {
        return 0x7F;
    }
    let sign = if x.is_sign_negative() { 0x80 } else { 0 };
    let a = x.abs();
    if a == 0.0 {
        return sign;
    }
    if a >= 448.0 {
        return sign | 0x7E;
    }
    let bits = a.to_bits();
    let exp = ((bits >> 23) & 0xFF) as i32 - 127;
    let frac = bits & 0x7F_FFFF;
    if exp < -6 {
        let scaled = a * 512.0;
        let m = scaled.round() as u32;
        if m == 0 {
            return sign;
        }
        if m >= 8 {
            return sign | (1 << 3);
        }
        return sign | (m as u8 & 0x7);
    }
    let e = (exp + 7) as u8;
    let m = (frac >> 20) as u8;
    let rem = frac & 0xF_FFFF;
    let mut out = sign | (e << 3) | m;
    if rem > 0x8_0000 || (rem == 0x8_0000 && (m & 1) == 1) {
        out = out.wrapping_add(1);
        if (out & 0x7F) == 0x7F {
            out = sign | 0x7E;
        }
    }
    out
}

/// Error function approximation (Abramowitz & Stegun 7.1.26, max error ~1e-7).
pub fn erf(x: f64) -> f64 {
    if x == 0.0 {
        return 0.0;
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * x);
    let poly = (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736)
        * t
        + 0.254_829_592)
        * t;
    sign * (1.0 - poly * (-x * x).exp())
}

pub fn erfc(x: f64) -> f64 {
    1.0 - erf(x)
}

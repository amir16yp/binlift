//! `msvcrt.dll`'s numbers: whole and random ones, and mathematics, also with
//! the arguments on the FPU's stack.

use crate::core::{global, *};
use lift_x86::state::State;


//= i32 abs|labs(i32) = x_abs
#[no_mangle]
pub extern "C" fn x_abs(v: i32) -> i32 {
    v.wrapping_abs()
}
//= q64 llabs|_abs64(q64) = x_llabs
#[no_mangle]
pub extern "C" fn x_llabs(v: i64) -> i64 {
    v.wrapping_abs()
}
//= q64 div(i32, i32)
//= q64 ldiv(i32, i32) = x_div
#[no_mangle]
pub extern "C" fn x_div(a: i32, b: i32) -> u64 {
    // `div_t` comes back in EDX:EAX.
    let (q, r) = (a.checked_div(b).unwrap_or(0), a.checked_rem(b).unwrap_or(0));
    q as u32 as u64 | (r as u32 as u64) << 32
}

fn seed() -> &'static mut u32 {
    global!(SEED: u32 = 1)
}
//= void srand(i32)
#[no_mangle]
pub extern "C" fn x_srand(to: u32) {
    *seed() = to;
}
//= i32 rand()
#[no_mangle]
pub extern "C" fn x_rand() -> i32 {
    let s = seed();
    *s = s.wrapping_mul(214013).wrapping_add(2531011);
    (*s >> 16 & 0x7fff) as i32
}
//= i32 rand_s(ptr)
#[no_mangle]
pub extern "C" fn x_rand_s(to: u32) -> i32 {
    let state = global!(STATE: u64 = 0);
    *state ^= unsafe { crate::host::blw_now() }.to_bits() | 1;
    *state = state.wrapping_mul(0x2545_f491_4f6c_dd1d) ^ (*state >> 27);
    write(to, (*state >> 32) as u32);
    0
}

macro_rules! one {
    ($($name:ident, $short:ident: $f:expr;)*) => { $(
        #[no_mangle]
        pub extern "C" fn $name(v: f64) -> f64 {
            let f: fn(f64) -> f64 = $f;
            f(v)
        }
        #[no_mangle]
        pub extern "C" fn $short(v: f32) -> f32 {
            let f: fn(f64) -> f64 = $f;
            f(v as f64) as f32
        }
    )* };
}
macro_rules! two {
    ($($name:ident, $short:ident: $f:expr;)*) => { $(
        #[no_mangle]
        pub extern "C" fn $name(a: f64, b: f64) -> f64 {
            let f: fn(f64, f64) -> f64 = $f;
            f(a, b)
        }
        #[no_mangle]
        pub extern "C" fn $short(a: f32, b: f32) -> f32 {
            let f: fn(f64, f64) -> f64 = $f;
            f(a as f64, b as f64) as f32
        }
    )* };
}

//= double floor(double)
//= float floorf(float)
//= double ceil(double)
//= float ceilf(float)
//= double fabs(double)
//= float fabsf(float)
//= double sqrt(double)
//= float sqrtf(float)
//= double sin(double)
//= float sinf(float)
//= double cos(double)
//= float cosf(float)
//= double tan(double)
//= float tanf(float)
//= double asin(double)
//= float asinf(float)
//= double acos(double)
//= float acosf(float)
//= double atan(double)
//= float atanf(float)
//= double sinh(double)
//= float sinhf(float)
//= double cosh(double)
//= float coshf(float)
//= double tanh(double)
//= float tanhf(float)
//= double asinh(double)
//= float asinhf(float)
//= double acosh(double)
//= float acoshf(float)
//= double atanh(double)
//= float atanhf(float)
//= double exp(double)
//= float expf(float)
//= double exp2(double)
//= float exp2f(float)
//= double expm1(double)
//= float expm1f(float)
//= double log(double)
//= float logf(float)
//= double log2(double)
//= float log2f(float)
//= double log10(double)
//= float log10f(float)
//= double log1p(double)
//= float log1pf(float)
//= double cbrt(double)
//= float cbrtf(float)
//= double erf(double)
//= float erff(float)
//= double erfc(double)
//= float erfcf(float)
//= double lgamma(double)
//= float lgammaf(float)
//= double tgamma(double)
//= float tgammaf(float)
//= double round(double)
//= float roundf(float)
//= double trunc(double)
//= float truncf(float)
//= double rint|nearbyint(double) = x_rint
//= float rintf|nearbyintf(float) = x_rintf
one! {
    x_floor, x_floorf: f64::floor;
    x_ceil, x_ceilf: f64::ceil;
    x_fabs, x_fabsf: f64::abs;
    x_sqrt, x_sqrtf: f64::sqrt;
    x_sin, x_sinf: f64::sin;
    x_cos, x_cosf: f64::cos;
    x_tan, x_tanf: f64::tan;
    x_asin, x_asinf: f64::asin;
    x_acos, x_acosf: f64::acos;
    x_atan, x_atanf: f64::atan;
    x_sinh, x_sinhf: f64::sinh;
    x_cosh, x_coshf: f64::cosh;
    x_tanh, x_tanhf: f64::tanh;
    x_asinh, x_asinhf: f64::asinh;
    x_acosh, x_acoshf: f64::acosh;
    x_atanh, x_atanhf: f64::atanh;
    x_exp, x_expf: f64::exp;
    x_exp2, x_exp2f: f64::exp2;
    x_expm1, x_expm1f: f64::exp_m1;
    x_log, x_logf: f64::ln;
    x_log2, x_log2f: f64::log2;
    x_log10, x_log10f: f64::log10;
    x_log1p, x_log1pf: f64::ln_1p;
    x_cbrt, x_cbrtf: f64::cbrt;
    x_erf, x_erff: libm::erf;
    x_erfc, x_erfcf: libm::erfc;
    x_lgamma, x_lgammaf: libm::lgamma;
    x_tgamma, x_tgammaf: libm::tgamma;
    x_round, x_roundf: f64::round;
    x_trunc, x_truncf: f64::trunc;
    x_rint, x_rintf: f64::round_ties_even;
}
//= double atan2(double, double)
//= float atan2f(float, float)
//= double pow(double, double)
//= float powf(float, float)
//= double fmod(double, double)
//= float fmodf(float, float)
//= double hypot|_hypot(double, double) = x_hypot
//= float hypotf(float, float)
//= double copysign|_copysign(double, double) = x_copysign
//= float copysignf|_copysignf(float, float) = x_copysignf
//= double fmax(double, double)
//= float fmaxf(float, float)
//= double fmin(double, double)
//= float fminf(float, float)
//= double fdim(double, double)
//= float fdimf(float, float)
//= double remainder(double, double)
//= float remainderf(float, float)
two! {
    x_atan2, x_atan2f: f64::atan2;
    x_pow, x_powf: f64::powf;
    x_fmod, x_fmodf: |a, b| a % b;
    x_hypot, x_hypotf: f64::hypot;
    x_copysign, x_copysignf: f64::copysign;
    x_fmax, x_fmaxf: f64::max;
    x_fmin, x_fminf: f64::min;
    x_fdim, x_fdimf: |a, b| if a > b { a - b } else if a.is_nan() || b.is_nan() { f64::NAN } else { 0.0 };
    x_remainder, x_remainderf: libm::remainder;
}

fn scale(v: f64, mut by: i32) -> f64 {
    let mut v = v;
    while by != 0 {
        let step = by.clamp(-1000, 1000);
        v *= 2f64.powi(step);
        by -= step;
        if v == 0.0 || v.is_infinite() || v.is_nan() {
            break;
        }
    }
    v
}
//= double ldexp(double, i32)
//= double scalbn(double, i32) = x_ldexp
#[no_mangle]
pub extern "C" fn x_ldexp(v: f64, by: i32) -> f64 {
    scale(v, by)
}
//= double frexp(double, ptr)
#[no_mangle]
pub extern "C" fn x_frexp(v: f64, exponent: u32) -> f64 {
    if v == 0.0 || !v.is_finite() {
        write(exponent, 0i32);
        return v;
    }
    let (mut m, mut e) = (v, 0i32);
    while m.abs() >= 1.0 {
        (m, e) = (m / 2.0, e + 1);
    }
    while m.abs() < 0.5 {
        (m, e) = (m * 2.0, e - 1);
    }
    write(exponent, e);
    m
}
//= double modf(double, ptr)
#[no_mangle]
pub extern "C" fn x_modf(v: f64, whole: u32) -> f64 {
    write(whole, v.trunc());
    if v.is_infinite() {
        0f64.copysign(v)
    } else {
        (v - v.trunc()).copysign(v)
    }
}
//= i32 lrint|lround(double) = x_lround
#[no_mangle]
pub extern "C" fn x_lround(v: f64) -> i32 {
    v.round() as i32
}
//= q64 llrint|llround(double) = x_llround
#[no_mangle]
pub extern "C" fn x_llround(v: f64) -> i64 {
    v.round() as i64
}
//= i32 _finite(double)
#[no_mangle]
pub extern "C" fn x__finite(v: f64) -> i32 {
    v.is_finite() as i32
}
//= i32 _isnan(double)
#[no_mangle]
pub extern "C" fn x__isnan(v: f64) -> i32 {
    v.is_nan() as i32
}
//= i16 _dclass(double)
#[no_mangle]
pub extern "C" fn x__dclass(v: f64) -> u16 {
    use std::num::FpCategory::*;
    (match v.classify() {
        Nan => 2i16,
        Infinite => 1,
        Zero => 0,
        Subnormal => -2,
        Normal => -1,
    }) as u16
}
//= double _chgsign(double)
#[no_mangle]
pub extern "C" fn x__chgsign(v: f64) -> f64 {
    -v
}
// The FPU is as the lifted code has it, whatever is asked.
//= i32 _controlfp|_control87(i32, i32) => 589855
//= i32 _clearfp|_statusfp() => 0
//= void _fpreset() => 0
//= i32 _controlfp_s(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x__controlfp_s(now: u32, _value: u32, _mask: u32) -> i32 {
    put(now, 589855u32);
    0
}

/// Take the top of the FPU's stack, where these are given their arguments.
fn pop(cpu: *mut State) -> f64 {
    let fpu = unsafe { &mut (*cpu).fpu };
    let top = (fpu.status >> 11 & 7) as usize;
    let (m, se) = fpu.regs[top];
    fpu.empty |= 1 << top;
    fpu.status = fpu.status & !0x3800 | ((top as u16 + 1) & 7) << 11;
    let sign = if se & 0x8000 != 0 { -1.0 } else { 1.0 };
    let e = (se & 0x7fff) as i32;
    match e {
        0x7fff if m << 1 == 0 => sign * f64::INFINITY,
        0x7fff => f64::NAN,
        // The mantissa has its first bit, so it is 63 places up.
        _ => sign * scale(m as f64, e - 16383 - 63),
    }
}
//= void _ftol|_ftol2|_ftol2_sse(cpu) = x__ftol
#[no_mangle]
pub extern "C" fn x__ftol(cpu: *mut State) {
    let v = pop(cpu);
    let n = if v >= -9.2233720368547758e18 && v < 9.2233720368547758e18 { v as i64 } else { i64::MIN };
    let s = unsafe { &mut *cpu };
    s.gpr[0] = n as u64 & 0xffff_ffff;
    s.gpr[2] = (n as u64) >> 32;
}
macro_rules! on_stack {
    ($($name:ident: $f:expr;)*) => { $(
        #[no_mangle]
        pub extern "C" fn $name(cpu: *mut State) {
            let f: fn(f64) -> f64 = $f;
            let v = pop(cpu);
            push_double(cpu, f(v));
        }
    )* };
}
//= void _CIacos(cpu)
//= void _CIasin(cpu)
//= void _CIatan(cpu)
//= void _CIcos(cpu)
//= void _CIsin(cpu)
//= void _CItan(cpu)
//= void _CIsqrt(cpu)
//= void _CIexp(cpu)
//= void _CIlog(cpu)
//= void _CIlog10(cpu)
//= void _CIcosh(cpu)
//= void _CIsinh(cpu)
//= void _CItanh(cpu)
on_stack! {
    x__CIacos: f64::acos;
    x__CIasin: f64::asin;
    x__CIatan: f64::atan;
    x__CIcos: f64::cos;
    x__CIsin: f64::sin;
    x__CItan: f64::tan;
    x__CIsqrt: f64::sqrt;
    x__CIexp: f64::exp;
    x__CIlog: f64::ln;
    x__CIlog10: f64::log10;
    x__CIcosh: f64::cosh;
    x__CIsinh: f64::sinh;
    x__CItanh: f64::tanh;
}
macro_rules! on_stack_two {
    ($($name:ident: $f:expr;)*) => { $(
        #[no_mangle]
        pub extern "C" fn $name(cpu: *mut State) {
            let f: fn(f64, f64) -> f64 = $f;
            // The second is on top.
            let b = pop(cpu);
            let a = pop(cpu);
            push_double(cpu, f(a, b));
        }
    )* };
}
//= void _CIpow(cpu)
//= void _CIatan2(cpu)
//= void _CIfmod(cpu)
on_stack_two! {
    x__CIpow: f64::powf;
    x__CIatan2: f64::atan2;
    x__CIfmod: |a, b| a % b;
}

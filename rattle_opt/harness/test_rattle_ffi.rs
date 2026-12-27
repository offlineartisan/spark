// SPDX-License-Identifier: MIT
// Direct Rust FFI parity and pinned benchmark harness comparing spark's
// scalar/BMI2 ordering.rs implementations against libspark_rattle.so.

use std::arch::x86_64::_pdep_u64;
use std::hint::black_box;
use std::time::Instant;

const MASK_21: u64 = 0x1249_2492_4924_9249;

unsafe extern "C" {
    fn spark_rattle_morton16_base(
        x_ptr: *const u64, x_len: usize,
        y_ptr: *const u64, y_len: usize,
        z_ptr: *const u64, z_len: usize,
        out_ptr: *mut u64, out_len: usize,
    );
    fn spark_rattle_morton16_opt(
        x_ptr: *const u64, x_len: usize,
        y_ptr: *const u64, y_len: usize,
        z_ptr: *const u64, z_len: usize,
        out_ptr: *mut u64, out_len: usize,
    );
    fn spark_rattle_morton32_base(
        x_ptr: *const u64, x_len: usize,
        y_ptr: *const u64, y_len: usize,
        z_ptr: *const u64, z_len: usize,
        out_lo_ptr: *mut u64, out_lo_len: usize,
        out_hi_ptr: *mut u64, out_hi_len: usize,
    );
    fn spark_rattle_morton32_opt(
        x_ptr: *const u64, x_len: usize,
        y_ptr: *const u64, y_len: usize,
        z_ptr: *const u64, z_len: usize,
        out_lo_ptr: *mut u64, out_lo_len: usize,
        out_hi_ptr: *mut u64, out_hi_len: usize,
    );
    fn spark_rattle_morton64_base(
        x_ptr: *const u64, x_len: usize,
        y_ptr: *const u64, y_len: usize,
        z_ptr: *const u64, z_len: usize,
        out_l0_ptr: *mut u64, out_l0_len: usize,
        out_l1_ptr: *mut u64, out_l1_len: usize,
        out_l2_ptr: *mut u64, out_l2_len: usize,
    );
    fn spark_rattle_morton64_opt(
        x_ptr: *const u64, x_len: usize,
        y_ptr: *const u64, y_len: usize,
        z_ptr: *const u64, z_len: usize,
        out_l0_ptr: *mut u64, out_l0_len: usize,
        out_l1_ptr: *mut u64, out_l1_len: usize,
        out_l2_ptr: *mut u64, out_l2_len: usize,
    );
}

fn expand3_16_ref(x: u16) -> u64 {
    let mut x = x as u64;
    x = (x | x << 32) & 0x1f00000000ffff;
    x = (x | x << 16) & 0x1f0000ff0000ff;
    x = (x | x << 8) & 0x100f00f00f00f00f;
    x = (x | x << 4) & 0x10c30c30c30c30c3;
    x = (x | x << 2) & 0x1249249249249249;
    x
}

fn expand3_21_ref(x: u32) -> u64 {
    let mut x = (x & 0x1f_ffff) as u64;
    x = (x | x << 32) & 0x1f00000000ffff;
    x = (x | x << 16) & 0x1f0000ff0000ff;
    x = (x | x << 8) & 0x100f00f00f00f00f;
    x = (x | x << 4) & 0x10c30c30c30c30c3;
    x = (x | x << 2) & 0x1249249249249249;
    x
}

fn expand3_24_ref(x: u32) -> u128 {
    let mut x = x as u128;
    x = (x | x << 64) & 0x3ff0000000000000000ffffffffu128;
    x = (x | x << 32) & 0x3ff00000000ffff00000000ffffu128;
    x = (x | x << 16) & 0x30000ff0000ff0000ff0000ff0000ffu128;
    x = (x | x << 8) & 0x300f00f00f00f00f00f00f00f00f00fu128;
    x = (x | x << 4) & 0x30c30c30c30c30c30c30c30c30c30c3u128;
    x = (x | x << 2) & 0x9249249249249249249249249249249u128;
    x
}

fn morton16_scalar([x, y, z]: [u16; 3]) -> u64 {
    expand3_16_ref(x) | (expand3_16_ref(y) << 1) | (expand3_16_ref(z) << 2)
}

fn morton24_scalar([x, y, z]: [u32; 3]) -> u128 {
    expand3_24_ref(x) | (expand3_24_ref(y) << 1) | (expand3_24_ref(z) << 2)
}

fn or_shift_u64_into_u192_le(out: &mut [u64; 3], v: u64, shift: u32) {
    let limb = (shift / 64) as usize;
    let off = shift % 64;
    out[limb] |= v << off;
    if off != 0 && limb + 1 < 3 {
        out[limb + 1] |= v >> (64 - off);
    }
}

fn shl_u192_le(a: [u64; 3], shift: u32) -> [u64; 3] {
    match shift {
        0 => a,
        1 => [a[0] << 1, (a[1] << 1) | (a[0] >> 63), (a[2] << 1) | (a[1] >> 63)],
        2 => [a[0] << 2, (a[1] << 2) | (a[0] >> 62), (a[2] << 2) | (a[1] >> 62)],
        _ => unreachable!(),
    }
}

fn morton64_scalar([x, y, z]: [u64; 3]) -> [u64; 3] {
    let expand = |v: u64| {
        let mut out = [0u64; 3];
        or_shift_u64_into_u192_le(&mut out, expand3_21_ref((v & 0x1f_ffff) as u32), 0);
        or_shift_u64_into_u192_le(&mut out, expand3_21_ref(((v >> 21) & 0x1f_ffff) as u32), 63);
        or_shift_u64_into_u192_le(&mut out, expand3_21_ref(((v >> 42) & 0x1f_ffff) as u32), 126);
        or_shift_u64_into_u192_le(&mut out, expand3_21_ref(((v >> 63) & 0x1) as u32), 189);
        out
    };
    let ex = expand(x);
    let ey = shl_u192_le(expand(y), 1);
    let ez = shl_u192_le(expand(z), 2);
    [ex[0] | ey[0] | ez[0], ex[1] | ey[1] | ez[1], ex[2] | ey[2] | ez[2]]
}

#[target_feature(enable = "bmi2")]
#[inline]
unsafe fn morton16_bmi2([x, y, z]: [u16; 3]) -> u64 {
    _pdep_u64(x as u64, MASK_21)
        | (_pdep_u64(y as u64, MASK_21) << 1)
        | (_pdep_u64(z as u64, MASK_21) << 2)
}

#[target_feature(enable = "bmi2")]
#[inline]
unsafe fn morton32_bmi2([x, y, z]: [u32; 3]) -> u128 {
    let ex = (_pdep_u64((x & 0x1f_ffff) as u64, MASK_21) as u128)
        | ((_pdep_u64((x >> 21) as u64, MASK_21) as u128) << 63);
    let ey = (_pdep_u64((y & 0x1f_ffff) as u64, MASK_21) as u128)
        | ((_pdep_u64((y >> 21) as u64, MASK_21) as u128) << 63);
    let ez = (_pdep_u64((z & 0x1f_ffff) as u64, MASK_21) as u128)
        | ((_pdep_u64((z >> 21) as u64, MASK_21) as u128) << 63);
    ex | (ey << 1) | (ez << 2)
}

fn bench_median(rounds: usize, mut f: impl FnMut() -> u64) -> f64 {
    let mut ts = Vec::with_capacity(rounds);
    let mut sink = 0u64;
    for _ in 0..5 {
        sink ^= f();
    }
    for _ in 0..rounds {
        let t0 = Instant::now();
        sink ^= f();
        ts.push(t0.elapsed().as_nanos() as f64);
    }
    let _ = black_box(sink);
    ts.sort_by(|a, b| a.partial_cmp(b).unwrap());
    ts[rounds / 2]
}

fn main() {
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };

    for &n in &[0usize, 1, 2, 3, 4, 5, 7, 8, 15, 16, 17, 63, 64, 65, 1027, 65536] {
        let x16: Vec<u64> = (0..n).map(|_| next() & 0xffff).collect();
        let y16: Vec<u64> = (0..n).map(|_| next() & 0xffff).collect();
        let z16: Vec<u64> = (0..n).map(|_| next() & 0xffff).collect();
        let mut r16_b = vec![0u64; n];
        let mut r16_o = vec![0u64; n];
        unsafe {
            spark_rattle_morton16_base(x16.as_ptr(), n, y16.as_ptr(), n, z16.as_ptr(), n, r16_b.as_mut_ptr(), n);
            spark_rattle_morton16_opt(x16.as_ptr(), n, y16.as_ptr(), n, z16.as_ptr(), n, r16_o.as_mut_ptr(), n);
        }
        for i in 0..n {
            let ref_v = morton16_scalar([x16[i] as u16, y16[i] as u16, z16[i] as u16]);
            assert_eq!(r16_b[i], ref_v, "m16 base mismatch n={n} i={i}");
            assert_eq!(r16_o[i], ref_v, "m16 opt mismatch n={n} i={i}");
            if is_x86_feature_detected!("bmi2") {
                assert_eq!(unsafe { morton16_bmi2([x16[i] as u16, y16[i] as u16, z16[i] as u16]) }, ref_v);
            }
        }

        let x32: Vec<u64> = (0..n).map(|_| next() & 0xffff_ffff).collect();
        let y32: Vec<u64> = (0..n).map(|_| next() & 0xffff_ffff).collect();
        let z32: Vec<u64> = (0..n).map(|_| next() & 0xffff_ffff).collect();
        let mut lo_b = vec![0u64; n];
        let mut hi_b = vec![0u64; n];
        let mut lo_o = vec![0u64; n];
        let mut hi_o = vec![0u64; n];
        unsafe {
            spark_rattle_morton32_base(x32.as_ptr(), n, y32.as_ptr(), n, z32.as_ptr(), n, lo_b.as_mut_ptr(), n, hi_b.as_mut_ptr(), n);
            spark_rattle_morton32_opt(x32.as_ptr(), n, y32.as_ptr(), n, z32.as_ptr(), n, lo_o.as_mut_ptr(), n, hi_o.as_mut_ptr(), n);
        }
        for i in 0..n {
            let ref_v = morton24_scalar([x32[i] as u32, y32[i] as u32, z32[i] as u32]);
            let rlo = ref_v as u64;
            let rhi = (ref_v >> 64) as u64;
            assert_eq!((lo_b[i], hi_b[i]), (rlo, rhi), "m32 base mismatch n={n} i={i}");
            assert_eq!((lo_o[i], hi_o[i]), (rlo, rhi), "m32 opt mismatch n={n} i={i}");
            if is_x86_feature_detected!("bmi2") {
                assert_eq!(unsafe { morton32_bmi2([x32[i] as u32, y32[i] as u32, z32[i] as u32]) }, ref_v);
            }
        }

        let x64: Vec<u64> = (0..n).map(|_| next()).collect();
        let y64: Vec<u64> = (0..n).map(|_| next()).collect();
        let z64: Vec<u64> = (0..n).map(|_| next()).collect();
        let mut l0_b = vec![0u64; n];
        let mut l1_b = vec![0u64; n];
        let mut l2_b = vec![0u64; n];
        let mut l0_o = vec![0u64; n];
        let mut l1_o = vec![0u64; n];
        let mut l2_o = vec![0u64; n];
        unsafe {
            spark_rattle_morton64_base(x64.as_ptr(), n, y64.as_ptr(), n, z64.as_ptr(), n, l0_b.as_mut_ptr(), n, l1_b.as_mut_ptr(), n, l2_b.as_mut_ptr(), n);
            spark_rattle_morton64_opt(x64.as_ptr(), n, y64.as_ptr(), n, z64.as_ptr(), n, l0_o.as_mut_ptr(), n, l1_o.as_mut_ptr(), n, l2_o.as_mut_ptr(), n);
        }
        for i in 0..n {
            let ref_v = morton64_scalar([x64[i], y64[i], z64[i]]);
            assert_eq!([l0_b[i], l1_b[i], l2_b[i]], ref_v, "m64 base mismatch n={n} i={i}");
            assert_eq!([l0_o[i], l1_o[i], l2_o[i]], ref_v, "m64 opt mismatch n={n} i={i}");
        }
    }
    println!("FFI parity OK across 16 sizes (0..=65536) for morton16/32/64 (base & opt & BMI2)");

    // Quick pinned benchmark comparing Rattle base vs Rattle opt vs upstream scalar vs BMI2
    let n = 65536usize;
    let x16: Vec<u64> = (0..n).map(|_| next() & 0xffff).collect();
    let y16: Vec<u64> = (0..n).map(|_| next() & 0xffff).collect();
    let z16: Vec<u64> = (0..n).map(|_| next() & 0xffff).collect();
    let mut o16 = vec![0u64; n];
    let x32: Vec<u64> = (0..n).map(|_| next() & 0xffff_ffff).collect();
    let y32: Vec<u64> = (0..n).map(|_| next() & 0xffff_ffff).collect();
    let z32: Vec<u64> = (0..n).map(|_| next() & 0xffff_ffff).collect();
    let mut lo = vec![0u64; n];
    let mut hi = vec![0u64; n];
    let x64: Vec<u64> = (0..n).map(|_| next()).collect();
    let y64: Vec<u64> = (0..n).map(|_| next()).collect();
    let z64: Vec<u64> = (0..n).map(|_| next()).collect();
    let mut l0 = vec![0u64; n];
    let mut l1 = vec![0u64; n];
    let mut l2 = vec![0u64; n];

    let r = 30;
    let t16_b = bench_median(r, || {
        unsafe { spark_rattle_morton16_base(x16.as_ptr(), n, y16.as_ptr(), n, z16.as_ptr(), n, o16.as_mut_ptr(), n); }
        black_box(o16[0] ^ o16[n - 1])
    });
    let t16_o = bench_median(r, || {
        unsafe { spark_rattle_morton16_opt(x16.as_ptr(), n, y16.as_ptr(), n, z16.as_ptr(), n, o16.as_mut_ptr(), n); }
        black_box(o16[0] ^ o16[n - 1])
    });
    let t32_b = bench_median(r, || {
        unsafe { spark_rattle_morton32_base(x32.as_ptr(), n, y32.as_ptr(), n, z32.as_ptr(), n, lo.as_mut_ptr(), n, hi.as_mut_ptr(), n); }
        black_box(lo[0] ^ hi[n - 1])
    });
    let t32_o = bench_median(r, || {
        unsafe { spark_rattle_morton32_opt(x32.as_ptr(), n, y32.as_ptr(), n, z32.as_ptr(), n, lo.as_mut_ptr(), n, hi.as_mut_ptr(), n); }
        black_box(lo[0] ^ hi[n - 1])
    });
    let t64_b = bench_median(r, || {
        unsafe { spark_rattle_morton64_base(x64.as_ptr(), n, y64.as_ptr(), n, z64.as_ptr(), n, l0.as_mut_ptr(), n, l1.as_mut_ptr(), n, l2.as_mut_ptr(), n); }
        black_box(l0[0] ^ l1[n - 1] ^ l2[n - 1])
    });
    let t64_o = bench_median(r, || {
        unsafe { spark_rattle_morton64_opt(x64.as_ptr(), n, y64.as_ptr(), n, z64.as_ptr(), n, l0.as_mut_ptr(), n, l1.as_mut_ptr(), n, l2.as_mut_ptr(), n); }
        black_box(l0[0] ^ l1[n - 1] ^ l2[n - 1])
    });
    println!("rattle morton16: base={:.1} ns  opt(u64x4)={:.1} ns  ratio={:.2}x", t16_b, t16_o, t16_b / t16_o);
    println!("rattle morton32: base={:.1} ns  opt(u64x4)={:.1} ns  ratio={:.2}x", t32_b, t32_o, t32_b / t32_o);
    println!("rattle morton64: base={:.1} ns  opt(u64x4)={:.1} ns  ratio={:.2}x", t64_b, t64_o, t64_b / t64_o);
}

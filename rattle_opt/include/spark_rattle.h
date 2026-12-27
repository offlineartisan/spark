/* SPDX-License-Identifier: MIT */
#ifndef SPARK_RATTLE_H
#define SPARK_RATTLE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/*
 * Preconditions for all functions below:
 * - All pointers are non-NULL and output buffers do not alias inputs or each other.
 * - All slice lengths equal x_len.
 * - morton16: inputs are 16-bit/21-bit coordinates zero-extended in uint64_t.
 * - morton32: inputs are 32-bit coordinates zero-extended in uint64_t; outputs are LE u128 limbs.
 * - morton64: inputs are full uint64_t coordinates; outputs are LE u192 limbs.
 */

void spark_rattle_morton16_base(
    const uint64_t *x_ptr, size_t x_len,
    const uint64_t *y_ptr, size_t y_len,
    const uint64_t *z_ptr, size_t z_len,
    uint64_t *out_ptr, size_t out_len);

void spark_rattle_morton16_opt(
    const uint64_t *x_ptr, size_t x_len,
    const uint64_t *y_ptr, size_t y_len,
    const uint64_t *z_ptr, size_t z_len,
    uint64_t *out_ptr, size_t out_len);

void spark_rattle_morton32_base(
    const uint64_t *x_ptr, size_t x_len,
    const uint64_t *y_ptr, size_t y_len,
    const uint64_t *z_ptr, size_t z_len,
    uint64_t *out_lo_ptr, size_t out_lo_len,
    uint64_t *out_hi_ptr, size_t out_hi_len);

void spark_rattle_morton32_opt(
    const uint64_t *x_ptr, size_t x_len,
    const uint64_t *y_ptr, size_t y_len,
    const uint64_t *z_ptr, size_t z_len,
    uint64_t *out_lo_ptr, size_t out_lo_len,
    uint64_t *out_hi_ptr, size_t out_hi_len);

void spark_rattle_morton64_base(
    const uint64_t *x_ptr, size_t x_len,
    const uint64_t *y_ptr, size_t y_len,
    const uint64_t *z_ptr, size_t z_len,
    uint64_t *out_l0_ptr, size_t out_l0_len,
    uint64_t *out_l1_ptr, size_t out_l1_len,
    uint64_t *out_l2_ptr, size_t out_l2_len);

void spark_rattle_morton64_opt(
    const uint64_t *x_ptr, size_t x_len,
    const uint64_t *y_ptr, size_t y_len,
    const uint64_t *z_ptr, size_t z_len,
    uint64_t *out_l0_ptr, size_t out_l0_len,
    uint64_t *out_l1_ptr, size_t out_l1_len,
    uint64_t *out_l2_ptr, size_t out_l2_len);

#ifdef __cplusplus
}
#endif

#endif /* SPARK_RATTLE_H */

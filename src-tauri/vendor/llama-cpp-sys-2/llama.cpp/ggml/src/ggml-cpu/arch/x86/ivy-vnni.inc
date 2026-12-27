// IVY PATCH: multiplication of several tokens at once with VNNI instructions. Included by repack.cpp once per kind of VNNI,
// with IVY_DPBUSD set to that kind's instruction. From llama.cpp's pull requests 30036 (Q8_0, Yiwei Shao) and 33343
// (Q4_K, RonaldS-8), both MIT.

// R rows x 8P columns, R < 6: the row tails and the 1-row gemv.
// The 6-row main-loop tile is written out below to avoid spills and hoisting issues in MSVC.
template <int R, int P>
static inline void gemm_q8_0_8x4_q8_0_tile(int64_t                              nb,
                                           const block_q8_0x8 * GGML_RESTRICT   bp0,
                                           const block_q8_0x8 * GGML_RESTRICT   bp1,
                                           const block_q8_0 * GGML_RESTRICT     a,    // row 0; row r at a + r * nb
                                           const q8_0_vnni_comp * GGML_RESTRICT aux,  // row 0; row r at aux + r * nb
                                           float * GGML_RESTRICT                s,
                                           size_t                               bs) {
    __m256 acc[R][P];
    for (int r = 0; r < R; r++) {
        for (int p = 0; p < P; p++) {
            acc[r][p] = _mm256_setzero_ps();
        }
    }
    for (int64_t b = 0; b < nb; b++) {
        __m256i iacc[R][P];
        for (int r = 0; r < R; r++) {
            const __m256i comp = _mm256_set1_epi32(aux[r * nb + b].comp);
            for (int p = 0; p < P; p++) {
                iacc[r][p] = comp;
            }
        }
        const int8_t * aq[R];
        for (int r = 0; r < R; r++) {
            aq[r] = a[r * nb + b].qs;
        }
        for (int g = 0; g < 8; g++) {
            const __m256i w0 = _mm256_loadu_si256((const __m256i *) (bp0[b].qs + 32 * g));
            const __m256i w1 = P == 2 ? _mm256_loadu_si256((const __m256i *) (bp1[b].qs + 32 * g)) : w0;
            for (int r = 0; r < R; r++) {
                const __m256i av = mm256_bcast_i8x4(aq[r] + 4 * g);
                iacc[r][0]       = IVY_DPBUSD(iacc[r][0], w0, av);
                if (P == 2) {
                    iacc[r][1] = IVY_DPBUSD(iacc[r][1], w1, av);
                }
            }
        }
        const __m256 cs0 = GGML_F32Cx8_LOAD(bp0[b].d);
        const __m256 cs1 = P == 2 ? GGML_F32Cx8_LOAD(bp1[b].d) : cs0;
        for (int r = 0; r < R; r++) {
            const __m256 rs = _mm256_set1_ps(aux[r * nb + b].d);
            acc[r][0]       = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc[r][0]), _mm256_mul_ps(cs0, rs), acc[r][0]);
            if (P == 2) {
                acc[r][1] = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc[r][1]), _mm256_mul_ps(cs1, rs), acc[r][1]);
            }
        }
    }
    for (int r = 0; r < R; r++) {
        for (int p = 0; p < P; p++) {
            _mm256_storeu_ps(s + r * bs + 8 * p, acc[r][p]);
        }
    }
}

// 6 rows x 16 columns, the main-loop tile, written out.
// Instantiating the template above with R = 6 and P = 2 causes spills and hoisting issues in MSVC.
static void gemm_q8_0_8x4_q8_0_tile_6x16(int64_t                              nb,
                                         const block_q8_0x8 * GGML_RESTRICT   bp0,
                                         const block_q8_0x8 * GGML_RESTRICT   bp1,
                                         const block_q8_0 * GGML_RESTRICT     a,
                                         const q8_0_vnni_comp * GGML_RESTRICT aux,
                                         float * GGML_RESTRICT                s,
                                         size_t                               bs) {
    __m256 acc_00 = _mm256_setzero_ps();
    __m256 acc_01 = _mm256_setzero_ps();
    __m256 acc_10 = _mm256_setzero_ps();
    __m256 acc_11 = _mm256_setzero_ps();
    __m256 acc_20 = _mm256_setzero_ps();
    __m256 acc_21 = _mm256_setzero_ps();
    __m256 acc_30 = _mm256_setzero_ps();
    __m256 acc_31 = _mm256_setzero_ps();
    __m256 acc_40 = _mm256_setzero_ps();
    __m256 acc_41 = _mm256_setzero_ps();
    __m256 acc_50 = _mm256_setzero_ps();
    __m256 acc_51 = _mm256_setzero_ps();
    for (int64_t b = 0; b < nb; b++) {
        __m256i        iacc_00 = _mm256_set1_epi32(aux[0 * nb + b].comp);
        __m256i        iacc_01 = iacc_00;
        __m256i        iacc_10 = _mm256_set1_epi32(aux[1 * nb + b].comp);
        __m256i        iacc_11 = iacc_10;
        __m256i        iacc_20 = _mm256_set1_epi32(aux[2 * nb + b].comp);
        __m256i        iacc_21 = iacc_20;
        __m256i        iacc_30 = _mm256_set1_epi32(aux[3 * nb + b].comp);
        __m256i        iacc_31 = iacc_30;
        __m256i        iacc_40 = _mm256_set1_epi32(aux[4 * nb + b].comp);
        __m256i        iacc_41 = iacc_40;
        __m256i        iacc_50 = _mm256_set1_epi32(aux[5 * nb + b].comp);
        __m256i        iacc_51 = iacc_50;
        const int8_t * a0      = a[0 * nb + b].qs;
        const int8_t * a1      = a[1 * nb + b].qs;
        const int8_t * a2      = a[2 * nb + b].qs;
        const int8_t * a3      = a[3 * nb + b].qs;
        const int8_t * a4      = a[4 * nb + b].qs;
        const int8_t * a5      = a[5 * nb + b].qs;
        for (int g = 0; g < 8; g++) {
            const __m256i w0  = _mm256_loadu_si256((const __m256i *) (bp0[b].qs + 32 * g));
            const __m256i w1  = _mm256_loadu_si256((const __m256i *) (bp1[b].qs + 32 * g));
            const __m256i av0 = mm256_bcast_i8x4(a0 + 4 * g);
            iacc_00           = IVY_DPBUSD(iacc_00, w0, av0);
            iacc_01           = IVY_DPBUSD(iacc_01, w1, av0);
            const __m256i av1 = mm256_bcast_i8x4(a1 + 4 * g);
            iacc_10           = IVY_DPBUSD(iacc_10, w0, av1);
            iacc_11           = IVY_DPBUSD(iacc_11, w1, av1);
            const __m256i av2 = mm256_bcast_i8x4(a2 + 4 * g);
            iacc_20           = IVY_DPBUSD(iacc_20, w0, av2);
            iacc_21           = IVY_DPBUSD(iacc_21, w1, av2);
            const __m256i av3 = mm256_bcast_i8x4(a3 + 4 * g);
            iacc_30           = IVY_DPBUSD(iacc_30, w0, av3);
            iacc_31           = IVY_DPBUSD(iacc_31, w1, av3);
            const __m256i av4 = mm256_bcast_i8x4(a4 + 4 * g);
            iacc_40           = IVY_DPBUSD(iacc_40, w0, av4);
            iacc_41           = IVY_DPBUSD(iacc_41, w1, av4);
            const __m256i av5 = mm256_bcast_i8x4(a5 + 4 * g);
            iacc_50           = IVY_DPBUSD(iacc_50, w0, av5);
            iacc_51           = IVY_DPBUSD(iacc_51, w1, av5);
        }
        const __m256 cs0 = GGML_F32Cx8_LOAD(bp0[b].d);
        const __m256 cs1 = GGML_F32Cx8_LOAD(bp1[b].d);
        const __m256 rs0 = _mm256_set1_ps(aux[0 * nb + b].d);
        acc_00           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_00), _mm256_mul_ps(cs0, rs0), acc_00);
        acc_01           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_01), _mm256_mul_ps(cs1, rs0), acc_01);
        const __m256 rs1 = _mm256_set1_ps(aux[1 * nb + b].d);
        acc_10           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_10), _mm256_mul_ps(cs0, rs1), acc_10);
        acc_11           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_11), _mm256_mul_ps(cs1, rs1), acc_11);
        const __m256 rs2 = _mm256_set1_ps(aux[2 * nb + b].d);
        acc_20           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_20), _mm256_mul_ps(cs0, rs2), acc_20);
        acc_21           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_21), _mm256_mul_ps(cs1, rs2), acc_21);
        const __m256 rs3 = _mm256_set1_ps(aux[3 * nb + b].d);
        acc_30           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_30), _mm256_mul_ps(cs0, rs3), acc_30);
        acc_31           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_31), _mm256_mul_ps(cs1, rs3), acc_31);
        const __m256 rs4 = _mm256_set1_ps(aux[4 * nb + b].d);
        acc_40           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_40), _mm256_mul_ps(cs0, rs4), acc_40);
        acc_41           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_41), _mm256_mul_ps(cs1, rs4), acc_41);
        const __m256 rs5 = _mm256_set1_ps(aux[5 * nb + b].d);
        acc_50           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_50), _mm256_mul_ps(cs0, rs5), acc_50);
        acc_51           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_51), _mm256_mul_ps(cs1, rs5), acc_51);
    }
    _mm256_storeu_ps(s + 0 * bs, acc_00);
    _mm256_storeu_ps(s + 0 * bs + 8, acc_01);
    _mm256_storeu_ps(s + 1 * bs, acc_10);
    _mm256_storeu_ps(s + 1 * bs + 8, acc_11);
    _mm256_storeu_ps(s + 2 * bs, acc_20);
    _mm256_storeu_ps(s + 2 * bs + 8, acc_21);
    _mm256_storeu_ps(s + 3 * bs, acc_30);
    _mm256_storeu_ps(s + 3 * bs + 8, acc_31);
    _mm256_storeu_ps(s + 4 * bs, acc_40);
    _mm256_storeu_ps(s + 4 * bs + 8, acc_41);
    _mm256_storeu_ps(s + 5 * bs, acc_50);
    _mm256_storeu_ps(s + 5 * bs + 8, acc_51);
}

// 6 rows x 8 columns: the single-panel variant of gemm_q8_0_8x4_q8_0_tile_6x16.
static void gemm_q8_0_8x4_q8_0_tile_6x8(int64_t                              nb,
                                        const block_q8_0x8 * GGML_RESTRICT   bp0,
                                        const block_q8_0x8 * GGML_RESTRICT   bp1,
                                        const block_q8_0 * GGML_RESTRICT     a,
                                        const q8_0_vnni_comp * GGML_RESTRICT aux,
                                        float * GGML_RESTRICT                s,
                                        size_t                               bs) {
    UNUSED(bp1);
    __m256 acc_00 = _mm256_setzero_ps();
    __m256 acc_10 = _mm256_setzero_ps();
    __m256 acc_20 = _mm256_setzero_ps();
    __m256 acc_30 = _mm256_setzero_ps();
    __m256 acc_40 = _mm256_setzero_ps();
    __m256 acc_50 = _mm256_setzero_ps();
    for (int64_t b = 0; b < nb; b++) {
        __m256i        iacc_00 = _mm256_set1_epi32(aux[0 * nb + b].comp);
        __m256i        iacc_10 = _mm256_set1_epi32(aux[1 * nb + b].comp);
        __m256i        iacc_20 = _mm256_set1_epi32(aux[2 * nb + b].comp);
        __m256i        iacc_30 = _mm256_set1_epi32(aux[3 * nb + b].comp);
        __m256i        iacc_40 = _mm256_set1_epi32(aux[4 * nb + b].comp);
        __m256i        iacc_50 = _mm256_set1_epi32(aux[5 * nb + b].comp);
        const int8_t * a0      = a[0 * nb + b].qs;
        const int8_t * a1      = a[1 * nb + b].qs;
        const int8_t * a2      = a[2 * nb + b].qs;
        const int8_t * a3      = a[3 * nb + b].qs;
        const int8_t * a4      = a[4 * nb + b].qs;
        const int8_t * a5      = a[5 * nb + b].qs;
        for (int g = 0; g < 8; g++) {
            const __m256i w0  = _mm256_loadu_si256((const __m256i *) (bp0[b].qs + 32 * g));
            const __m256i av0 = mm256_bcast_i8x4(a0 + 4 * g);
            iacc_00           = IVY_DPBUSD(iacc_00, w0, av0);
            const __m256i av1 = mm256_bcast_i8x4(a1 + 4 * g);
            iacc_10           = IVY_DPBUSD(iacc_10, w0, av1);
            const __m256i av2 = mm256_bcast_i8x4(a2 + 4 * g);
            iacc_20           = IVY_DPBUSD(iacc_20, w0, av2);
            const __m256i av3 = mm256_bcast_i8x4(a3 + 4 * g);
            iacc_30           = IVY_DPBUSD(iacc_30, w0, av3);
            const __m256i av4 = mm256_bcast_i8x4(a4 + 4 * g);
            iacc_40           = IVY_DPBUSD(iacc_40, w0, av4);
            const __m256i av5 = mm256_bcast_i8x4(a5 + 4 * g);
            iacc_50           = IVY_DPBUSD(iacc_50, w0, av5);
        }
        const __m256 cs0 = GGML_F32Cx8_LOAD(bp0[b].d);
        const __m256 rs0 = _mm256_set1_ps(aux[0 * nb + b].d);
        acc_00           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_00), _mm256_mul_ps(cs0, rs0), acc_00);
        const __m256 rs1 = _mm256_set1_ps(aux[1 * nb + b].d);
        acc_10           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_10), _mm256_mul_ps(cs0, rs1), acc_10);
        const __m256 rs2 = _mm256_set1_ps(aux[2 * nb + b].d);
        acc_20           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_20), _mm256_mul_ps(cs0, rs2), acc_20);
        const __m256 rs3 = _mm256_set1_ps(aux[3 * nb + b].d);
        acc_30           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_30), _mm256_mul_ps(cs0, rs3), acc_30);
        const __m256 rs4 = _mm256_set1_ps(aux[4 * nb + b].d);
        acc_40           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_40), _mm256_mul_ps(cs0, rs4), acc_40);
        const __m256 rs5 = _mm256_set1_ps(aux[5 * nb + b].d);
        acc_50           = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_50), _mm256_mul_ps(cs0, rs5), acc_50);
    }
    _mm256_storeu_ps(s + 0 * bs, acc_00);
    _mm256_storeu_ps(s + 1 * bs, acc_10);
    _mm256_storeu_ps(s + 2 * bs, acc_20);
    _mm256_storeu_ps(s + 3 * bs, acc_30);
    _mm256_storeu_ps(s + 4 * bs, acc_40);
    _mm256_storeu_ps(s + 5 * bs, acc_50);
}

template <int P>
static void gemm_q8_0_8x4_q8_0_cols(int64_t                nb,
                                    const block_q8_0x8 *   bp0,
                                    const block_q8_0x8 *   bp1,
                                    const block_q8_0 *     a,
                                    const q8_0_vnni_comp * aux,
                                    float *                s,
                                    size_t                 bs,
                                    int                    nr) {
    int y = 0;
    for (; y + 6 <= nr; y += 6) {
        if constexpr (P == 2) {
            gemm_q8_0_8x4_q8_0_tile_6x16(nb, bp0, bp1, a + (size_t) y * nb, aux + (size_t) y * nb, s + (size_t) y * bs,
                                         bs);
        } else {
            gemm_q8_0_8x4_q8_0_tile_6x8(nb, bp0, bp1, a + (size_t) y * nb, aux + (size_t) y * nb, s + (size_t) y * bs,
                                        bs);
        }
    }
    switch (nr - y) {
        case 5:
            gemm_q8_0_8x4_q8_0_tile<5, P>(nb, bp0, bp1, a + (size_t) y * nb, aux + (size_t) y * nb, s + (size_t) y * bs,
                                          bs);
            break;
        case 4:
            gemm_q8_0_8x4_q8_0_tile<4, P>(nb, bp0, bp1, a + (size_t) y * nb, aux + (size_t) y * nb, s + (size_t) y * bs,
                                          bs);
            break;
        case 3:
            gemm_q8_0_8x4_q8_0_tile<3, P>(nb, bp0, bp1, a + (size_t) y * nb, aux + (size_t) y * nb, s + (size_t) y * bs,
                                          bs);
            break;
        case 2:
            gemm_q8_0_8x4_q8_0_tile<2, P>(nb, bp0, bp1, a + (size_t) y * nb, aux + (size_t) y * nb, s + (size_t) y * bs,
                                          bs);
            break;
        case 1:
            gemm_q8_0_8x4_q8_0_tile<1, P>(nb, bp0, bp1, a + (size_t) y * nb, aux + (size_t) y * nb, s + (size_t) y * bs,
                                          bs);
            break;
        default:
            break;
    }
}

static void gemm_q8_0_8x4_q8_0(int                        n,
                             float * GGML_RESTRICT      s,
                             size_t                     bs,
                             const void * GGML_RESTRICT vx,
                             const void * GGML_RESTRICT vy,
                             const void * GGML_RESTRICT vy_aux,
                             int                        nr,
                             int                        nc) {
    GGML_ASSERT(n % QK8_0 == 0 && nc % 8 == 0);
    const int64_t          nb     = n / QK8_0;
    const block_q8_0x8 *   panels = (const block_q8_0x8 *) vx;  // panel p = rows 8p..8p+7, nb blocks each
    const block_q8_0 *     a      = (const block_q8_0 *) vy;
    const q8_0_vnni_comp * aux    = (const q8_0_vnni_comp *) vy_aux;

    // one panel at a time for nr <= 8, two otherwise
    int x = 0;
    if (nr > 8) {
        for (; x + 16 <= nc; x += 16) {
            const block_q8_0x8 * bp0 = panels + (size_t) (x / 8) * nb;
            gemm_q8_0_8x4_q8_0_cols<2>(nb, bp0, bp0 + nb, a, aux, s + x, bs, nr);
        }
    }
    for (; x < nc; x += 8) {
        const block_q8_0x8 * bp0 = panels + (size_t) (x / 8) * nb;
        gemm_q8_0_8x4_q8_0_cols<1>(nb, bp0, bp0, a, aux, s + x, bs, nr);
    }
}

// 12 bytes of one sub block -> 8 scales in the low 64 bits, 8 mins in the high 64 bits (one byte per column)
static inline __m128i q4_K_8x8_unpack_scales_mins(const uint8_t * src) {
    static const uint32_t kmask1 = 0x3f3f3f3f;
    static const uint32_t kmask2 = 0x0f0f0f0f;
    static const uint32_t kmask3 = 0x03030303;

    uint32_t utmp[4];
    memcpy(utmp, src, 12);
    utmp[3] = ((utmp[2] >> 4) & kmask2) | (((utmp[1] >> 6) & kmask3) << 4);
    const uint32_t uaux = utmp[1] & kmask1;
    utmp[1] = (utmp[2] & kmask2) | (((utmp[0] >> 6) & kmask3) << 4);
    utmp[2] = uaux;
    utmp[0] &= kmask1;
    return _mm_set_epi32(utmp[3], utmp[2], utmp[1], utmp[0]);
}

// Output tile of 4*nrp rows x 8 columns. The weights of each 64-k step are unpacked once and reused by all rows.
// vshufps leaves the columns in order 0,1,4,5,2,3,6,7. This permutation is its own inverse, so perm is used for both the column data and the stores.
template <int nrp>
static void gemm_q4_K_8x8_q8_K_avxvnni_tile(const block_q4_Kx8 * GGML_RESTRICT b_ptr, const block_q8_Kx4 * const * a_ptrs, int64_t nb, float * GGML_RESTRICT s, size_t bs) {
    const __m256i m4b  = _mm256_set1_epi8(0x0F);
    const __m256i perm = _mm256_setr_epi32(0, 1, 4, 5, 2, 3, 6, 7);

    __m256 acc_rows[4 * nrp];
    __m256 acc_min_rows[4 * nrp];
    for (int i = 0; i < 4 * nrp; i++) {
        acc_rows[i]     = _mm256_setzero_ps();
        acc_min_rows[i] = _mm256_setzero_ps();
    }

    for (int64_t b = 0; b < nb; b++) {
        const __m256 col_scale_f32 = _mm256_permutevar8x32_ps(GGML_F32Cx8_LOAD(b_ptr[b].d), perm);
        const __m256 col_dmin_f32  = _mm256_permutevar8x32_ps(GGML_F32Cx8_LOAD(b_ptr[b].dmin), perm);

        // Two sub blocks per iteration
        for (int sb = 0; sb < QK_K / 64; sb++) {
            // rhs[j][g]: sub block 2*sb+j, k values 4*g..4*g+3 of the 8 columns
            __m256i rhs[2][8];
            const uint8_t * qs = b_ptr[b].qs + sb * 256;
            for (int c = 0; c < 4; c++) {
                const __m256 rhs_raw_0123 = _mm256_castsi256_ps(_mm256_loadu_si256((const __m256i *) (qs + 64 * c)));
                const __m256 rhs_raw_4567 = _mm256_castsi256_ps(_mm256_loadu_si256((const __m256i *) (qs + 64 * c + 32)));
                const __m256i rhs_lo = _mm256_castps_si256(_mm256_shuffle_ps(rhs_raw_0123, rhs_raw_4567, 0x88));
                const __m256i rhs_hi = _mm256_castps_si256(_mm256_shuffle_ps(rhs_raw_0123, rhs_raw_4567, 0xDD));
                rhs[0][2 * c]     = _mm256_and_si256(rhs_lo, m4b);
                rhs[0][2 * c + 1] = _mm256_and_si256(rhs_hi, m4b);
                rhs[1][2 * c]     = _mm256_and_si256(_mm256_srli_epi16(rhs_lo, 4), m4b);
                rhs[1][2 * c + 1] = _mm256_and_si256(_mm256_srli_epi16(rhs_hi, 4), m4b);
            }

            const __m128i mins_and_scales_0 = q4_K_8x8_unpack_scales_mins(b_ptr[b].scales + 24 * sb);
            const __m128i mins_and_scales_1 = q4_K_8x8_unpack_scales_mins(b_ptr[b].scales + 24 * sb + 12);
            const __m256i scale_0 = _mm256_permutevar8x32_epi32(_mm256_cvtepu8_epi32(mins_and_scales_0), perm);
            const __m256i scale_1 = _mm256_permutevar8x32_epi32(_mm256_cvtepu8_epi32(mins_and_scales_1), perm);
            // Mins of both sub blocks as int16 pairs per column, to multiply with the bsums pairs
            const __m256i mins_01 = _mm256_permutevar8x32_epi32(_mm256_cvtepu8_epi16(_mm_unpacklo_epi8(_mm_shuffle_epi32(mins_and_scales_0, 78), _mm_shuffle_epi32(mins_and_scales_1, 78))), perm);

            for (int rp = 0; rp < nrp; rp++) {
                // 4 rows interleaved in chunks of 8 bytes; sub block 2*sb at +0, 2*sb+1 at +128
                const int8_t * lhs = a_ptrs[rp][b].qs + sb * 256;
                __m256i iacc_0[4];
                __m256i iacc_1[4];
                for (int r = 0; r < 4; r++) {
                    iacc_0[r] = _mm256_setzero_si256();
                    iacc_1[r] = _mm256_setzero_si256();
                }
                for (int g = 0; g < 8; g++) {
                    const int8_t * lhs_g = lhs + 32 * (g >> 1) + 4 * (g & 1);
                    for (int r = 0; r < 4; r++) {
                        int32_t lhs_0, lhs_1;
                        memcpy(&lhs_0, lhs_g + 8 * r, 4);
                        memcpy(&lhs_1, lhs_g + 8 * r + 128, 4);
                        iacc_0[r] = IVY_DPBUSD(iacc_0[r], rhs[0][g], _mm256_set1_epi32(lhs_0));
                        iacc_1[r] = IVY_DPBUSD(iacc_1[r], rhs[1][g], _mm256_set1_epi32(lhs_1));
                    }
                }

                // Per row: q8 sums of sub blocks 2*sb and 2*sb+1 as one int16 pair
                const __m256i lhs_bsums = _mm256_loadu_si256((const __m256i *) (a_ptrs[rp][b].bsums + 16 * sb));
                int32_t bsums_01[4];
                _mm_storeu_si128((__m128i *) bsums_01, _mm_hadd_epi16(_mm256_castsi256_si128(lhs_bsums), _mm256_extractf128_si256(lhs_bsums, 1)));

                for (int r = 0; r < 4; r++) {
                    const int i = rp * 4 + r;
                    const __m256 row_scale_f32 = _mm256_set1_ps(a_ptrs[rp][b].d[r]);
                    const __m256i iacc = _mm256_add_epi32(_mm256_mullo_epi32(iacc_0[r], scale_0), _mm256_mullo_epi32(iacc_1[r], scale_1));
                    acc_rows[i] = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc), _mm256_mul_ps(col_scale_f32, row_scale_f32), acc_rows[i]);
                    const __m256i iacc_min = _mm256_madd_epi16(_mm256_set1_epi32(bsums_01[r]), mins_01);
                    acc_min_rows[i] = _mm256_fmadd_ps(_mm256_cvtepi32_ps(iacc_min), _mm256_mul_ps(col_dmin_f32, row_scale_f32), acc_min_rows[i]);
                }
            }
        }
    }

    for (int i = 0; i < 4 * nrp; i++) {
        _mm256_storeu_ps(s + i * bs, _mm256_permutevar8x32_ps(_mm256_sub_ps(acc_rows[i], acc_min_rows[i]), perm));
    }
}

static void gemm_q4_K_8x8_q8_K_avxvnni(int n, float * GGML_RESTRICT s, size_t bs, const void * GGML_RESTRICT vx, const void * GGML_RESTRICT vy, int nr, int nc) {
    const block_q4_Kx8 * b_ptr_start = (const block_q4_Kx8 *) vx;
    const block_q8_Kx4 * a_ptr_start = (const block_q8_Kx4 *) vy;
    const int64_t nb  = n / QK_K;
    const int64_t anr = nr - nr % 16;

    // 16 rows per tile, then the remaining rows 4 at a time
    int64_t y = 0;
    for (; y < anr / 4; y += 4) {
        const block_q8_Kx4 * a_ptrs[4];
        for (int i = 0; i < 4; i++) {
            a_ptrs[i] = a_ptr_start + (y + i) * nb;
        }
        for (int64_t x = 0; x < nc / 8; x++) {
            gemm_q4_K_8x8_q8_K_avxvnni_tile<4>(b_ptr_start + x * nb, a_ptrs, nb, s + y * 4 * bs + x * 8, bs);
        }
    }
    for (; y < nr / 4; y++) {
        const block_q8_Kx4 * a_ptrs[1] = { a_ptr_start + y * nb };
        for (int64_t x = 0; x < nc / 8; x++) {
            gemm_q4_K_8x8_q8_K_avxvnni_tile<1>(b_ptr_start + x * nb, a_ptrs, nb, s + y * 4 * bs + x * 8, bs);
        }
    }
}

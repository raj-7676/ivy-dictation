// IVY PATCH: weights in the processor's fast order ("CPU_REPACK", ggml/src/ggml-cpu/repack.cpp) for the audio encoder and
// the helper. llama.cpp does this for the main model only.
#pragma once

#include "ggml-backend.h"
#include "ggml-cpu.h"
#include "ggml.h"

#include <cstring>

// The processor's fast order, or null if this build or processor has none.
static inline ggml_backend_buffer_type_t ivy_fast_buft() {
    ggml_backend_dev_t dev = ggml_backend_dev_by_type(GGML_BACKEND_DEVICE_TYPE_CPU);
    auto get = (ggml_backend_dev_get_extra_bufts_t) ggml_backend_reg_get_proc_address(ggml_backend_dev_backend_reg(dev), "ggml_backend_dev_get_extra_bufts");
    ggml_backend_buffer_type_t * b = get ? get(dev) : nullptr;
    while (b && *b && strcmp(ggml_backend_buft_name(*b), "CPU_REPACK") != 0) {
        ++b;
    }
    return b ? *b : nullptr;
}

// Whether this processor multiplies [a, b] weights of this type faster in that order.
static inline bool ivy_fast_fits(ggml_backend_buffer_type_t buft, ggml_type type, int64_t a, int64_t b) {
    if (!buft || a % ggml_blck_size(type) != 0) {
        return false;
    }
    ggml_context * ctx = ggml_init({ 4 * ggml_tensor_overhead(), nullptr, true });
    ggml_tensor *  w   = ggml_new_tensor_2d(ctx, type, a, b);
    w->buffer = ggml_backend_buft_alloc_buffer(buft, 0);
    const bool ok = ggml_backend_dev_supports_op(ggml_backend_buft_get_device(buft), ggml_mul_mat(ctx, w, ggml_new_tensor_2d(ctx, GGML_TYPE_F32, a, 8)));
    ggml_backend_buffer_free(w->buffer);
    ggml_free(ctx);
    return ok;
}

// IVY PATCH: Ivy's helper model, a small "DFlash2" draft for Qwen3-ASR-1.7B. In one short pass it guesses the next
// tokens from what the main model computed so far; the main model then checks all of them in one pass of its own
// (src-tauri/src/live.rs), so the text stays the main model's and most of its passes are saved.
//
// The network is the one of llama.cpp's src/models/dflash.cpp (DFlash2, upstream since October 2026), built directly on
// ggml: no second llama_context, only the parts this one model needs, and "read the last pass, then guess" is one graph.

#include "mtmd.h"

#include "ggml-alloc.h"
#include "ggml-backend.h"
#include "ggml-cpu.h"
#include "ggml.h"
#include "gguf.h"
#include "ivy-fast.h"
#include "llama.h"
#include "src/llama-ext.h"
#include "src/llama-model.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstring>
#include <stdexcept>
#include <string>
#include <vector>

namespace {

struct helper_layer {
    ggml_tensor *attn_norm, *q, *k, *v, *o, *q_norm, *k_norm, *attn_conv, *attn_conv_base;
    ggml_tensor *ffn_norm, *gate, *up, *down, *ffn_conv, *ffn_conv_base;
    ggml_tensor *cache_k, *cache_v;  // [head size, key/value heads, cells]
};

constexpr int GRAPH_NODES = 2048;
constexpr int MAX_CELLS   = 2560;  // Ivy's longest pass: 120 s of audio (1,560 tokens) plus up to 784 tokens of text

}  // namespace

struct mtmd_ivy_helper {
    llama_context *     main_ctx = nullptr;
    const llama_model * main_mod = nullptr;

    std::vector<int32_t> tap;  // the main model's layers whose input the helper reads
    int   n_embd = 0, n_head = 0, n_head_kv = 0, n_rot = 0, block = 0, top_k = 0, rank = 0, kernel = 0, group = 0;
    float eps = 0.0f, freq_base = 0.0f;
    int   mask_token = 0;

    ggml_context *        wctx = nullptr;  // weights
    ggml_context *        cctx = nullptr;  // key/value cache
    ggml_backend_buffer_t wbuf = nullptr;
    ggml_context *        fctx = nullptr;  // weights in the processor's fast order, when there is no graphics card
    ggml_backend_buffer_t fbuf = nullptr;
    ggml_backend_buffer_t cbuf = nullptr;
    std::vector<ggml_backend_t> backends;  // the main model's device, then the processor
    ggml_backend_sched_t  sched = nullptr;
    std::vector<uint8_t>  graph_mem;

    ggml_tensor *fc = nullptr, *fc_norm = nullptr, *out_norm = nullptr, *sel_gate = nullptr, *sel_prev = nullptr, *sel_next = nullptr;
    std::vector<helper_layer> layers;

    int n_cells = 0;
    int n_read  = 0;             // cells 0..n_read follow the main model's memory
    int wait_n  = 0;             // of those, the last `wait_n` still lie in `rows` (written by the next graph)
    std::vector<float> rows;

    ~mtmd_ivy_helper() {
        for (const int32_t il : tap) {
            llama_set_embeddings_layer_inp(main_ctx, (uint32_t) il, false);
        }
        if (sched) { ggml_backend_sched_free(sched); }
        if (cbuf)  { ggml_backend_buffer_free(cbuf); }
        if (wbuf)  { ggml_backend_buffer_free(wbuf); }
        if (fbuf)  { ggml_backend_buffer_free(fbuf); }
        if (fctx)  { ggml_free(fctx); }
        if (cctx)  { ggml_free(cctx); }
        if (wctx)  { ggml_free(wctx); }
        for (auto * b : backends) { ggml_backend_free(b); }
    }

    int width() const { return n_embd * (int) tap.size(); }

    void load(const char * path, int n_threads);
    void copy_rows(int n);
    void run(int pos_rows, int n_rows, int32_t last, int pos, int n_guess, int32_t * out, float * sure);

    ggml_tensor * norm(ggml_context * ctx, ggml_tensor * x, ggml_tensor * w) const { return ggml_mul(ctx, ggml_rms_norm(ctx, x, eps), w); }
    ggml_tensor * rope(ggml_context * ctx, ggml_tensor * x, ggml_tensor * pos) const {
        return ggml_rope_ext(ctx, x, pos, nullptr, n_rot, GGML_ROPE_TYPE_NEOX, 0, freq_base, 1.0f, 0.0f, 1.0f, 32.0f, 1.0f);
    }
    ggml_tensor * conv(ggml_context * ctx, ggml_tensor * x, ggml_tensor * dyn, ggml_tensor * base, int side) const;
};

// The block's small convolution over the last `kernel` tokens: a learned weight plus one computed per 16 values.
ggml_tensor * mtmd_ivy_helper::conv(ggml_context * ctx, ggml_tensor * x, ggml_tensor * dyn, ggml_tensor * base, int side) const {
    const int64_t n = x->ne[1], groups = n_embd / group;
    ggml_tensor * sum = nullptr;
    for (int t = 0; t < std::min<int64_t>(kernel, n); ++t) {
        ggml_tensor * w = ggml_view_3d(ctx, dyn, 1, groups, n, sizeof(float), dyn->nb[1], (side * kernel + t) * groups * sizeof(float));
        w = ggml_reshape_2d(ctx, ggml_repeat_4d(ctx, w, group, groups, n, 1), n_embd, n);
        w = ggml_add(ctx, w, ggml_view_1d(ctx, base, n_embd, side * base->nb[2] + t * base->nb[1]));
        ggml_tensor * v = t == 0 ? x : ggml_pad_ext(ctx, ggml_view_2d(ctx, x, n_embd, n - t, x->nb[1], 0), 0, 0, t, 0, 0, 0, 0, 0);
        w = ggml_mul(ctx, w, v);
        sum = sum ? ggml_add(ctx, sum, w) : w;
    }
    return sum;
}

void mtmd_ivy_helper::load(const char * path, int n_threads) {
    gguf_init_params gp = { /*no_alloc*/ true, /*ctx*/ &wctx };
    gguf_context * g = gguf_init_from_file(path, gp);
    if (!g) {
        throw std::runtime_error("can't read the file");
    }
    struct closer { gguf_context * g; FILE * f; ~closer() { gguf_free(g); if (f) { fclose(f); } } } file { g, ggml_fopen(path, "rb") };
    if (!file.f) {
        throw std::runtime_error("can't open the file");
    }
    auto key = [&](const char * name) {
        const int64_t id = gguf_find_key(g, (std::string("dflash.") + name).c_str());
        if (id < 0) {
            throw std::runtime_error(std::string("missing setting ") + name);
        }
        return id;
    };
    auto num = [&](const char * name) { return (int) gguf_get_val_u32(g, key(name)); };
    n_embd    = num("embedding_length");
    n_head    = num("attention.head_count");
    n_head_kv = num("attention.head_count_kv");
    n_rot     = num("attention.key_length");
    block     = num("block_size");
    top_k     = num("selector_top_k");
    rank      = num("selector_rank");
    kernel    = num("conv_kernel_size");
    group     = num("conv_group_size");
    eps       = gguf_get_val_f32(g, key("attention.layer_norm_rms_epsilon"));
    freq_base = gguf_get_val_f32(g, key("rope.freq_base"));
    const int64_t tl = key("target_layers");
    const auto * ids = (const int32_t *) gguf_get_arr_data(g, tl);
    std::vector<int32_t> wanted(ids, ids + gguf_get_arr_n(g, tl));
    layers.resize(num("block_count"));

    main_mod = llama_get_model(main_ctx);
    if (llama_model_n_embd(main_mod) != n_embd || !main_mod->output || top_k < 1 || block < 2 || group < 1 || n_embd % group) {
        throw std::runtime_error("made for another model");
    }
    for (const int32_t il : wanted) {
        if (il < 0 || il >= llama_model_n_layer(main_mod)) {
            throw std::runtime_error("made for another model");
        }
    }
    const int64_t mk = gguf_find_key(g, "tokenizer.ggml.mask_token_id");
    mask_token = mk >= 0 ? (int) gguf_get_val_u32(g, mk) : 151705;

    // On the device the main model writes its text on, plus the processor, which the scheduler wants last.
    ggml_backend_dev_t dev = ggml_backend_buft_get_device(ggml_backend_buffer_get_type(main_mod->output->buffer));
    if (dev && ggml_backend_dev_type(dev) != GGML_BACKEND_DEVICE_TYPE_CPU) {
        backends.push_back(ggml_backend_dev_init(dev, nullptr));
    }
    backends.push_back(ggml_backend_init_by_type(GGML_BACKEND_DEVICE_TYPE_CPU, nullptr));
    for (auto * b : backends) {
        if (!b) {
            throw std::runtime_error("no device");
        }
    }
    ggml_backend_cpu_set_n_threads(backends.back(), n_threads);
    ggml_backend_buffer_type_t buft = ggml_backend_get_default_buffer_type(backends.front());

    // The processor multiplies most of the weights faster in an order of its own.
    ggml_backend_buffer_type_t fast = backends.size() > 1 ? nullptr : ivy_fast_buft();
    ggml_context * meta = wctx;
    wctx = ggml_init({ ggml_tensor_overhead() * (size_t) gguf_get_n_tensors(g), nullptr, true });
    fctx = ggml_init({ ggml_tensor_overhead() * (size_t) gguf_get_n_tensors(g), nullptr, true });
    for (ggml_tensor * t = ggml_get_first_tensor(meta); t; t = ggml_get_next_tensor(meta, t)) {
        // The two selector tables are looked up by row, never multiplied.
        const bool rows = strcmp(t->name, "selector_predecessor.weight") == 0 || strcmp(t->name, "selector_successor.weight") == 0;
        const bool f    = fast && !rows && ggml_n_dims(t) == 2 && ggml_is_quantized(t->type) && ivy_fast_fits(fast, t->type, t->ne[0], t->ne[1]);
        ggml_set_name(ggml_dup_tensor(f ? fctx : wctx, t), t->name);
    }
    ggml_free(meta);

    auto get = [&](const std::string & name) {
        ggml_tensor * t = ggml_get_tensor(wctx, name.c_str());
        t = t ? t : ggml_get_tensor(fctx, name.c_str());
        if (!t) {
            throw std::runtime_error("missing part " + name);
        }
        return t;
    };
    fc       = get("fc.weight");
    fc_norm  = get("enc.output_norm.weight");
    out_norm = get("output_norm.weight");
    sel_gate = get("selector_hidden.weight");
    sel_prev = get("selector_predecessor.weight");
    sel_next = get("selector_successor.weight");
    if (fc->ne[0] != (int64_t) n_embd * (int64_t) wanted.size()) {
        throw std::runtime_error("made for another model");
    }

    n_cells = std::min<int>(MAX_CELLS, llama_n_ctx(main_ctx));
    cctx = ggml_init({ ggml_tensor_overhead() * layers.size() * 2, nullptr, true });
    for (size_t il = 0; il < layers.size(); ++il) {
        const std::string p = "blk." + std::to_string(il) + ".";
        layers[il] = {
            get(p + "attn_norm.weight"), get(p + "attn_q.weight"), get(p + "attn_k.weight"), get(p + "attn_v.weight"),
            get(p + "attn_output.weight"), get(p + "attn_q_norm.weight"), get(p + "attn_k_norm.weight"),
            get(p + "attn_conv_proj.weight"), get(p + "attn_conv_base"),
            get(p + "ffn_norm.weight"), get(p + "ffn_gate.weight"), get(p + "ffn_up.weight"), get(p + "ffn_down.weight"),
            get(p + "ffn_conv_proj.weight"), get(p + "ffn_conv_base"),
            ggml_new_tensor_3d(cctx, GGML_TYPE_F16, n_rot, n_head_kv, n_cells),
            ggml_new_tensor_3d(cctx, GGML_TYPE_F16, n_rot, n_head_kv, n_cells),
        };
    }

    wbuf = ggml_backend_alloc_ctx_tensors_from_buft(wctx, buft);
    cbuf = ggml_backend_alloc_ctx_tensors_from_buft(cctx, buft);
    if (ggml_get_first_tensor(fctx)) {
        fbuf = ggml_backend_alloc_ctx_tensors_from_buft(fctx, fast);
    }
    if (!wbuf || !cbuf || (ggml_get_first_tensor(fctx) && !fbuf)) {
        throw std::runtime_error("not enough memory");
    }
    ggml_backend_buffer_set_usage(wbuf, GGML_BACKEND_BUFFER_USAGE_WEIGHTS);
    if (fbuf) {
        ggml_backend_buffer_set_usage(fbuf, GGML_BACKEND_BUFFER_USAGE_WEIGHTS);
    }
    ggml_backend_buffer_clear(cbuf, 0);
    std::vector<uint8_t> data;
    for (int64_t i = 0; i < gguf_get_n_tensors(g); ++i) {
        ggml_tensor * t = get(gguf_get_tensor_name(g, i));
        const auto at = (long long) (gguf_get_data_offset(g) + gguf_get_tensor_offset(g, i));
        data.resize(ggml_nbytes(t));
#ifdef _WIN32
        const bool found = _fseeki64(file.f, at, SEEK_SET) == 0;
#else
        const bool found = fseeko(file.f, at, SEEK_SET) == 0;
#endif
        if (!found || fread(data.data(), 1, data.size(), file.f) != data.size()) {
            throw std::runtime_error("the file is cut short");
        }
        ggml_backend_tensor_set(t, data.data(), 0, data.size());
    }

    sched = ggml_backend_sched_new(backends.data(), nullptr, (int) backends.size(), GRAPH_NODES, false, true);
    graph_mem.resize(ggml_tensor_overhead() * GRAPH_NODES + ggml_graph_overhead_custom(GRAPH_NODES, false));

    // From here on the main model keeps these layers' inputs of every pass.
    tap = wanted;
    for (const int32_t il : tap) {
        llama_set_embeddings_layer_inp(main_ctx, (uint32_t) il, true);
    }
}

// The main model's values of its last pass, tokens 0..n, side by side per token.
void mtmd_ivy_helper::copy_rows(int n) {
    rows.resize((size_t) std::max(n, block) * width());
    for (size_t k = 0; k < tap.size(); ++k) {
        const float * src = llama_get_embeddings_layer_inp(main_ctx, (uint32_t) tap[k]);
        for (int i = 0; i < n; ++i) {
            memcpy(rows.data() + (size_t) i * width() + k * n_embd, src + (size_t) i * n_embd, n_embd * sizeof(float));
        }
    }
}

// Writes `n_rows` waiting rows into the cache at pos_rows; then, with n_guess > 0, guesses the tokens after `last`.
void mtmd_ivy_helper::run(int pos_rows, int n_rows, int32_t last, int pos, int n_guess, int32_t * out, float * sure) {
    ggml_context * ctx = ggml_init({ graph_mem.size(), graph_mem.data(), true });
    ggml_cgraph *  gf  = ggml_new_graph_custom(ctx, GRAPH_NODES, false);
    auto input = [&](ggml_type type, int64_t a, int64_t b) {
        ggml_tensor * t = ggml_new_tensor_2d(ctx, type, a, b);
        ggml_set_input(t);
        return t;
    };
    auto store = [&](ggml_tensor * cache, ggml_tensor * x, int n, int at) {
        ggml_tensor * src = ggml_view_3d(ctx, x, n_rot, n_head_kv, n, x->nb[1], x->nb[2], 0);
        ggml_build_forward_expand(gf, ggml_cpy(ctx, src, ggml_view_3d(ctx, cache, n_rot, n_head_kv, n, cache->nb[1], cache->nb[2], at * cache->nb[2])));
    };

    // Up to a block of rows always runs as a whole block: the graphics driver builds a program per width on first use.
    const int n_pad = n_rows > 0 && n_rows < block ? block : n_rows;
    ggml_tensor *in_rows = nullptr, *in_rows_pos = nullptr;
    if (n_rows > 0) {
        in_rows     = input(GGML_TYPE_F32, width(), n_pad);
        in_rows_pos = input(GGML_TYPE_I32, n_pad, 1);
        ggml_tensor * x = norm(ctx, ggml_mul_mat(ctx, fc, in_rows), fc_norm);
        for (auto & l : layers) {
            ggml_tensor * k = norm(ctx, ggml_reshape_3d(ctx, ggml_mul_mat(ctx, l.k, x), n_rot, n_head_kv, n_pad), l.k_norm);
            ggml_tensor * v = ggml_reshape_3d(ctx, ggml_mul_mat(ctx, l.v, x), n_rot, n_head_kv, n_pad);
            store(l.cache_k, rope(ctx, k, in_rows_pos), n_rows, pos_rows);
            store(l.cache_v, v, n_rows, pos_rows);
        }
    }

    ggml_tensor *in_tokens = nullptr, *in_pos = nullptr, *in_last = nullptr, *in_mask = nullptr, *cand = nullptr, *score = nullptr;
    const int n = n_guess + 1;
    if (n_guess > 0) {
        in_tokens = input(GGML_TYPE_I32, n, 1);
        in_pos    = input(GGML_TYPE_I32, n, 1);
        in_last   = input(GGML_TYPE_I32, top_k, 1);
        in_mask   = input(GGML_TYPE_F16, pos + n, n);
        // On the graphics card the output matrix is also the embedding table when the two are one ("tied"). The processor keeps
        // that matrix in an order of its own, where a row can't be looked up.
        const bool tied = backends.size() > 1 && strcmp(ggml_get_name(main_mod->output), "token_embd.weight") == 0;
        ggml_tensor * h = ggml_get_rows(ctx, tied ? main_mod->output : main_mod->tok_embd, in_tokens);
        for (auto & l : layers) {
            ggml_tensor * x   = norm(ctx, h, l.attn_norm);
            ggml_tensor * dyn = ggml_mul_mat(ctx, l.attn_conv, x);
            x = conv(ctx, x, dyn, l.attn_conv_base, 0);
            ggml_tensor * q = norm(ctx, ggml_reshape_3d(ctx, ggml_mul_mat(ctx, l.q, x), n_rot, n_head, n), l.q_norm);
            ggml_tensor * k = norm(ctx, ggml_reshape_3d(ctx, ggml_mul_mat(ctx, l.k, x), n_rot, n_head_kv, n), l.k_norm);
            ggml_tensor * v = ggml_reshape_3d(ctx, ggml_mul_mat(ctx, l.v, x), n_rot, n_head_kv, n);
            store(l.cache_k, rope(ctx, k, in_pos), n, pos);
            store(l.cache_v, v, n, pos);
            // Every token of the block sees all cells before the block, and of the block only itself and what is before it:
            // that is how this helper was trained ("sliding_window_non_causal": false in its settings). llama.cpp's
            // dflash.cpp lets it see the whole block, and then it gets fewer words right (4.79 a pass instead of 5.13).
            auto cells = [&](ggml_tensor * c) { return ggml_permute(ctx, ggml_view_3d(ctx, c, n_rot, n_head_kv, pos + n, c->nb[1], c->nb[2], 0), 0, 2, 1, 3); };
            x = ggml_flash_attn_ext(ctx, ggml_permute(ctx, rope(ctx, q, in_pos), 0, 2, 1, 3), cells(l.cache_k), cells(l.cache_v), in_mask,
                                    1.0f / sqrtf((float) n_rot), 0.0f, 0.0f);
            x = ggml_mul_mat(ctx, l.o, ggml_reshape_2d(ctx, x, (int64_t) n_rot * n_head, n));
            h = ggml_add(ctx, conv(ctx, x, dyn, l.attn_conv_base, 1), h);

            x   = norm(ctx, h, l.ffn_norm);
            dyn = ggml_mul_mat(ctx, l.ffn_conv, x);
            x   = conv(ctx, x, dyn, l.ffn_conv_base, 0);
            x   = ggml_mul(ctx, ggml_silu(ctx, ggml_mul_mat(ctx, l.gate, x)), ggml_mul_mat(ctx, l.up, x));
            x   = ggml_mul_mat(ctx, l.down, x);
            h   = ggml_add(ctx, conv(ctx, x, dyn, l.ffn_conv_base, 1), h);
        }
        h = norm(ctx, h, out_norm);
        h = ggml_view_2d(ctx, h, n_embd, n_guess, h->nb[1], h->nb[1]);  // the first token is known

        // The best `top_k` tokens at each place, and how well each follows each candidate of the place before.
        ggml_tensor * logits = ggml_mul_mat(ctx, main_mod->output, h);
        const int64_t n_vocab = logits->ne[0];
        cand = ggml_top_k(ctx, logits, top_k);
        ggml_tensor * unary = ggml_get_rows(ctx, ggml_reshape_3d(ctx, logits, 1, n_vocab, n_guess), cand);  // [1, top_k, n_guess]
        ggml_tensor * next  = ggml_reshape_3d(ctx, ggml_get_rows(ctx, sel_next, ggml_reshape_1d(ctx, cand, (int64_t) top_k * n_guess)), rank, top_k, n_guess);
        ggml_tensor * prev  = ggml_reshape_3d(ctx, ggml_get_rows(ctx, sel_prev, in_last), rank, top_k, 1);
        if (n_guess > 1) {
            ggml_tensor * before = ggml_get_rows(ctx, sel_prev, ggml_view_1d(ctx, cand, (int64_t) top_k * (n_guess - 1), 0));
            prev = ggml_concat(ctx, prev, ggml_reshape_3d(ctx, before, rank, top_k, n_guess - 1), 2);
        }
        prev  = ggml_mul(ctx, prev, ggml_reshape_3d(ctx, ggml_mul_mat(ctx, sel_gate, h), rank, 1, n_guess));
        score = ggml_mul_mat(ctx, next, prev);  // [top_k, top_k of the place before, n_guess]
        score = ggml_add(ctx, score, ggml_reshape_3d(ctx, unary, top_k, 1, n_guess));
        ggml_set_output(cand);
        ggml_set_output(score);
        ggml_build_forward_expand(gf, score);
    }

    ggml_backend_sched_reset(sched);
    bool ok = ggml_backend_sched_alloc_graph(sched, gf);
    if (ok) {
        std::vector<int32_t> ints;
        auto range = [&](ggml_tensor * t, int from) {
            ints.resize(t->ne[0]);
            for (size_t i = 0; i < ints.size(); ++i) { ints[i] = from + (int32_t) i; }
            ggml_backend_tensor_set(t, ints.data(), 0, ggml_nbytes(t));
        };
        if (n_rows > 0) {
            ggml_backend_tensor_set(in_rows, rows.data(), 0, ggml_nbytes(in_rows));
            range(in_rows_pos, pos_rows);
        }
        if (n_guess > 0) {
            ints.assign(n, mask_token);
            ints[0] = last;
            ggml_backend_tensor_set(in_tokens, ints.data(), 0, ggml_nbytes(in_tokens));
            range(in_pos, pos);
            ints.assign(top_k, last);
            ggml_backend_tensor_set(in_last, ints.data(), 0, ggml_nbytes(in_last));
            std::vector<ggml_fp16_t> mask((size_t) (pos + n) * n, ggml_fp32_to_fp16(0.0f));
            for (int i = 0; i < n; ++i) {
                std::fill(mask.begin() + (size_t) i * (pos + n) + pos + i + 1, mask.begin() + (size_t) (i + 1) * (pos + n), ggml_fp32_to_fp16(-INFINITY));
            }
            ggml_backend_tensor_set(in_mask, mask.data(), 0, ggml_nbytes(in_mask));
        }
        ok = ggml_backend_sched_graph_compute(sched, gf) == GGML_STATUS_SUCCESS;
    }
    if (ok && n_guess > 0) {
        std::vector<int32_t> ids((size_t) top_k * n_guess);
        std::vector<float>   s((size_t) top_k * top_k * n_guess);
        ggml_backend_tensor_get(cand, ids.data(), 0, ids.size() * sizeof(int32_t));
        ggml_backend_tensor_get(score, s.data(), 0, s.size() * sizeof(float));
        int before = 0;
        for (int i = 0; i < n_guess; ++i) {
            const float * r = s.data() + ((size_t) i * top_k + before) * top_k;
            before = (int) (std::max_element(r, r + top_k) - r);
            float sum = 0.0f;
            for (int k = 0; k < top_k; ++k) { sum += std::exp(r[k] - r[before]); }
            out[i]  = ids[(size_t) i * top_k + before];
            sure[i] = 1.0f / sum;
        }
    }
    ggml_free(ctx);
    if (!ok) {
        throw std::runtime_error("the helper's pass failed");
    }
}

mtmd_ivy_helper * mtmd_ivy_helper_init(llama_context * main_ctx, const char * path, int32_t n_threads) {
    auto * h = new mtmd_ivy_helper;
    h->main_ctx = main_ctx;
    try {
        h->load(path, n_threads);
        return h;
    } catch (const std::exception & e) {
        fprintf(stderr, "Ivy helper: %s\n", e.what());
        delete h;
        return nullptr;
    }
}

void mtmd_ivy_helper_free(mtmd_ivy_helper * h) {
    delete h;
}

void mtmd_ivy_helper_forget(mtmd_ivy_helper * h) {
    h->n_read = h->wait_n = 0;
}

bool mtmd_ivy_helper_read(mtmd_ivy_helper * h, int32_t pos, int32_t n) {
    try {
        if (n < 1 || pos < 0 || pos > h->n_read || pos + n > h->n_cells) {
            mtmd_ivy_helper_forget(h);
            return false;
        }
        if (h->wait_n > 0 && pos == h->n_read) {
            h->run(h->n_read - h->wait_n, h->wait_n, 0, 0, 0, nullptr, nullptr);
        }
        h->wait_n = 0;
        h->copy_rows(n);
        if (n > h->block) {
            h->run(pos, n, 0, 0, 0, nullptr, nullptr);
        } else {
            h->wait_n = n;
        }
        h->n_read = pos + n;
        return true;
    } catch (const std::exception & e) {
        fprintf(stderr, "Ivy helper: %s\n", e.what());
        mtmd_ivy_helper_forget(h);
        return false;
    }
}

int32_t mtmd_ivy_helper_guess(mtmd_ivy_helper * h, int32_t last, int32_t pos, int32_t n_max, int32_t * out, float * sure) {
    const int n = std::min(n_max, h->block - 1);
    if (n < 1 || pos != h->n_read || pos < 1 || pos + n + 1 > h->n_cells) {
        return 0;
    }
    try {
        const int waiting = h->wait_n;
        h->wait_n = 0;
        h->run(pos - waiting, waiting, last, pos, n, out, sure);
        return n;
    } catch (const std::exception & e) {
        fprintf(stderr, "Ivy helper: %s\n", e.what());
        mtmd_ivy_helper_forget(h);
        return 0;
    }
}

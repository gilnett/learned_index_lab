# SIMD Local Search & Adaptive Epsilon Tuning (v0.5.0)

This page documents two complementary mechanisms introduced in `v0.5.0` to improve local verification efficiency and space-latency trade-offs: hardware-accelerated corridor scans (`src/search.rs`) and curvature-driven local epsilon tuning (`src/adaptive.rs`).

---

## 1. Hardware-Aware Epsilon (`build_cache_aligned`)

On x86_64 and AArch64 processors, L1 data cache lines are `64` bytes wide (`8` contiguous `u64` keys). `PgmIndex::build_cache_aligned` and `MultilevelPgmIndex::build_cache_aligned` compute:

\\[\epsilon = \frac{\text{CACHE\_LINE\_BYTES}}{\text{sizeof}(\text{u64})} = \frac{64}{8} = 8\\]

This bounds the nominal error span \\(2\epsilon = 16\\) keys to `128` bytes (`2` cache lines when aligned, or `3` cache lines at worst when unaligned across a 64-byte boundary for \\(2\epsilon + 1 = 17\\) keys = `136` bytes).

---

## 2. SIMD & Branchless Local Corridor Search (`src/search.rs`)

After predicting the approximate position \\(\hat{y} = \text{round}(\text{intercept} + \text{slope} \cdot (x - k\_0))\\), the index verifies the bounded slice `data[low..=high]` (clamped using `saturating_sub` and `saturating_add` to prevent `isize` overflow on extreme key deltas):

| Architecture / Window Length | Dispatch Path | Key Comparison Primitive |
| :--- | :--- | :--- |
| x86_64 (AVX2 detected at runtime, `4..=64` keys) | `lower_bound_avx2` | `_mm256_loadu_si256` + `1u64 << 63` sign bias + `_mm256_cmpgt_epi64` + `_mm256_movemask_pd` |
| AArch64 (NEON detected at runtime, `2..=64` keys) | `lower_bound_neon` | `vld1q_u64` + unsigned `vcltq_u64` |
| Portable short window (`<= 16` keys) | `lower_bound_scalar` | Branchless counting loop (`count += usize::from(x < target)`) |
| Large window (`> 64` keys) | Standard library | `slice::partition_point` |

### Unsigned 64-bit Comparison Safety on AVX2
AVX2 provides signed 64-bit comparison (`_mm256_cmpgt_epi64`) rather than unsigned. XORing both operands with `1u64 << 63` maps `[0, u64::MAX]` monotonically onto `[i64::MIN, i64::MAX]`, preserving exact unsigned ordering across the `i64::MAX` / `i64::MAX + 1` boundary. Unaligned loads (`_mm256_loadu_si256`) permit arbitrary sub-slice offsets without alignment preconditions.

---

## 3. Adaptive Local Epsilon Auto-Tuning (`AdaptivePgmIndex`, PLEX Principles)

A single global \\(\epsilon\\) applies the same error corridor to both flat linear regions and high-curvature regions. Following the self-tuning ideas of PLEX (Stoian et al., 2021), `AdaptivePgmIndex` stores a per-segment `epsilon: u16` inside `AdaptiveSegment`:

- **Configuration validation (`AdaptiveConfig`)**: rejects `min_epsilon == 0`, `min_epsilon > max_epsilon`, and non-finite or negative `curvature_threshold` with explicit `AdaptiveError` variants.
- **Curvature adaptation**: when a segment closes, the builder evaluates normalized slope variation between adjacent segments and segment span. Regions with high slope variation widen \\(\epsilon\\) toward `max_epsilon` to restrain segment growth; long smooth regions tighten \\(\epsilon\\) toward `min_epsilon`.
- **Optional memory budget (`memory_budget_bytes`)**: when configured, the builder increases the effective floor epsilon in bounded geometric steps until metadata fits within the budget or reaches `max_epsilon`.
- **Inspection**: `AdaptivePgmIndex::pareto_report()` returns a `ParetoReport` containing `num_keys`, `num_segments`, `metadata_bytes`, `min_epsilon_used`, `max_epsilon_used`, and `mean_epsilon`.

---

## References

- **Stoian, M., Kipf, A., Marcus, R., & Kraska, T. (2021)**: *"PLEX: Towards Practical Learned Indexing"* – [arXiv:2108.05117](https://arxiv.org/abs/2108.05117) · [PDF](https://arxiv.org/pdf/2108.05117)
- **Ferragina, P., & Vinciguerra, G. (2020)**: *"The PGM-index: a fully-dynamic compressed learned index with provable worst-case bounds"* – [PVLDB PDF](https://www.vldb.org/pvldb/vol13/p1162-ferragina.pdf)

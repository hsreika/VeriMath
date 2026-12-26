# How exact arithmetic engines handle small and large values

[Measurements and decisions](README.md) · [Reproduction](reproduce.md)

Source review on 26 December 2026. Each code link identifies the file and revision examined. The direct timings use Blood v0.0.23 and Rust builds on one Windows machine. The other projects supply design and testing precedents. Their benchmark numbers do not enter our comparisons.

## Blood

### Fractions

The [released package][Storage-and-normalization] keeps either a signed numerator and unsigned denominator in two words or a pair of arbitrary-precision integers. All construction paths enforce a positive denominator, reduce common factors and choose small storage whenever the reduced value fits. This makes [equality][Exact-extraction-and-equality] and [hashing][Hash-implementation] inexpensive. A change to any constructor can violate both contracts. The boundary cases in [sign handling][Sign-and-constructor-boundaries] matter because the magnitude of the most negative integer exceeds the largest positive integer of the same width.

The useful invariant in [small sums][Small-addition-implementation] and [large sums][Mixed-and-large-addition] is that only a factor shared by the original denominators can still divide the reduced cross-sum. The large path avoids a final GCD against the full product. [Multiplication][Multiplication-cross-cancellation] cancels across operands and [division][Dispatch-and-division] exchanges the right-hand components after excluding zero. [Comparison][Comparison-paths] exploits sign and size before expensive work. Rust can express the bounded products directly in 128 bits. We use a checked signed sum and restart from the original fractions on overflow. This keeps the common path simple and makes a separate signed two-word arithmetic layer unnecessary.

An [upstream dyadic workload][Issue-#6051] motivated [a specialization][PR-#6712] visible in the [development snapshot][Small-dyadic-paths]. Shifting a numerator aligns two power-of-two denominators. Trailing zero counts locate exactly the removable common power. The [large implementation][Large-dyadic/equal-denominator-paths] and [regression cases][Dyadic-regression-tests] show why a benchmark restricted to decimal or uniformly random inputs can miss this pattern. We tried a separate small dyadic product branch. It helped that distribution but added work elsewhere. It stays outside the engine.

### Integers, decimal input and memory

* [BigInt][Canonical-BigInt-and-cap] uses signed magnitude with little-endian 64-bit limbs and canonical zero. [Multiplication][Multiplication-and-squaring] combines word and square paths, schoolbook convolution and Karatsuba, with a [20-word threshold][Thresholds] for suitable operands. Schoolbook multiplication takes O(mn) limb products. Balanced Karatsuba reduces four half-size products to three, giving O(n^1.585) with more scratch space. Thresholds depend on the representation and hardware. We keep the locked Rust integer kernels.
* [Division][Quotient-refinement] specializes the single-word case and refines quotient estimates on normalized multiword values. [Exponentiation][Division-and-power] squares repeatedly, requiring logarithmically many multiplications in the exponent, with increasing operand costs. VeriMath retains the checks on intermediate coefficients. An exact final value cannot justify skipping a rejected intermediate.
* [Binary GCD][Small-and-mixed-GCD] strips powers of two and repeatedly subtracts. A single remainder pass over a large magnitude reduces a mixed pair to two words. We use that mixed strategy. The [Lehmer implementation][Lehmer-driver-and-scratch-selection] batches quotient steps from high limbs and reuses four scratch arrays up to 4,096 bits before moving to vectors. Its package boundary involves hexadecimal conversions. [Moving GCD closer to BigInt][PR-#2848] addresses that cost. In Rust, direct magnitude access already avoids that round trip. A new general-purpose large GCD would add significant maintenance cost.
* The [rational reader][Rational-parser] handles signs, decimal scales, exponents and invalid input positions. The [integer reader][Chunked-decimal-accumulation] accumulates 16-digit groups. Repeated multiplication of an expanding magnitude by a word takes quadratic work in the number of groups. [Formatting][Decimal-formatting] divides by large powers of ten. [Large-input research][Issue-#6448] and [exponent diagnostics][PR-#926] concern different scales from our short literals. A short checked accumulator is enough here. Larger tokens still follow the general parser.
* [Decimal][Representation] fits a 96-bit mantissa, sign and bounded scale in 16 bytes. It [removes trailing zeros][Trailing-zero-normalization] and offers [checked exact division][Exact-division]. A bounded scale cannot store one third. VeriMath constructs the exact integer ratio, including for short decimal input. The [geometry library][Geometry-types-and-numerical-conventions] uses [fixed-size matrices][Fixed-size-matrix-layout] and floating-point vector operations. Its contiguous layouts are instructive. Its rounding rules would change exact matrix comparisons.
* [Wide integer primitives][Intrinsic-contracts], a [typed arena][Dense-typed-arena] and [vector capacity management][Capacity-and-mutation-primitives] reduce temporary work. Blood's [inliner][Bounded-inlining] limits growth, and [escape analysis][Escaping-storage-analysis] controls lifetime-sensitive optimizations. Our private Rust enum uses a nonzero denominator to give the compiler an unused representation for the variant tag. It requires no pointer tagging, lifetime extensions or unsafe code. Layout and binary sizes are measurements for this target.

### Verification and measurement

The package has [allocation tests][Allocation-and-constructor-tests], [pipeline checks][Additional-allocation-assertions], [independent arithmetic][Independent-exact-reference] and [cross-checked vectors][Cross-verified-vectors]. We followed the principle of verifying both the value and its reduced storage. A checksum protects the timed loop. A second untimed comparison checks every Blood numerator and denominator against Python Fraction.

The separate [benchmark suite][Benchmark-methods] distinguishes algorithm choices, implementation styles and unchecked shortcuts. Its [receipts][Version-and-noise-disclosure] and [compiler pin][Compiler-pin] describe a different toolchain. For this study we built a small driver from the [matching release][Blood-release] with the [Windows prerequisites][Windows-prerequisites] and [LLVM 21.1.8][LLVM-release]. The driver reads prepared operands, performs exactly one operation per pair, extracts both reduced components and adds the same checksum in each implementation.

The [other project called Blood][Project-scope-and-limits] is a separate research compiler with generation-stamped references. Its [integer library][Integer-arithmetic] includes fixed-width powers, Euclidean GCD and LCM. It did not supply an equivalent arbitrary-precision rational kernel. Only anomalyco/blood appears in the timings.

## Other designs

| Source | Mechanism | Implication for VeriMath |
| --- | --- | --- |
| [num-rational 0.4.2][numR0] | Generic normalization and [operator implementations][numR2]. [Ordering][numR3] can compare successive quotients to avoid fixed-width overflow. | The old path already had a shortcut for products and quotients. A separate unmodified library control measures that distinction. A canonical internal fraction can hash its two fields directly. |
| [num-bigint 0.4.8][numB1] and [num-integer 0.1.47][numI0] | Zero and one word already fit inline. [Big integer GCD][numB5] shifts and subtracts. [Multiplication][numB6] switches among long multiplication, unequal-size splitting, Karatsuba and Toom-3. [Conversion][numB9] groups digits by radix. | Zero small-arithmetic allocations were possible before this work. Savings predominantly come from smaller containers, fewer temporary conversions, and fewer long GCDs. |
| [Malachite][mal1] | Separate sign and [natural magnitudes][mal0], a second GCD against the shared factor in [addition][mal2], and [cancellation][mal3] or [direct squares][mal4] when the inputs permit it. [Benchmarks][mal8] group by bit length. [Tests][mal9] check identities. | Keep the small and mixed distributions separate. Use the shared-factor proof. A same-operand square specialization needs measurements on powers and matrix workloads first. |
| [GMP 6.2.1 mirror][gmp0] | [Canonicalization][gmp1], reduced [addition][gmp2], [products][gmp3] and [quotients][gmp4], size checks before [comparison][gmp5], and multiword [GCD][gmp6]. | Cancel before large products. A modulo-word reduction takes one pass over the large operand. Implementing new limb arithmetic would duplicate a mature backend. |
| [Rug][rug0] | Reuse destinations and defer arithmetic to GMP. The [older small wrapper][rug1] and [borrowed view][rug2] illustrate subtle ownership constraints around inline buffers. | Keep large values immutable through shared borrows and use ordinary owned Rust values for small intermediates. Avoid self-referential storage and FFI. |
| [Julia][julia0] | Generic integer pair, checked [arithmetic][julia2], [comparisons][julia3], separate [BigInt][julia4] and [boundary tests][julia6]. | Widen before multiplying. VeriMath automatically promotes on overflow. Zero denominators must follow the verifier's existing error policy. |
| [SymPy][sympy0] | Symbolic construction specializes integers and common values. Its separate [PythonMPQ][sympy2] coefficient arithmetic uses [denominator reduction][sympy3] and [cross-cancellation][sympy4]. | Keep coefficient arithmetic distinct from the symbolic value and domain policy. Interning expressions could consume memory across untrusted requests. |
| [SymEngine][se0] | A selectable integer backend, [integer results when the denominator becomes one][se1] and [rational tests][se3]. | Specialize integers within a single exact value type. Symbolic infinity and NaN conventions cannot replace VeriMath's treatment of undefined input. |
| [FLINT][flint0] | Tagged integers with word-sized [sums][flint1] and [products][flint3]. Rational polynomials can share a [denominator][flint7]. [Multiplication][flint6], [derivatives][flint8], [integrals][flint9] and [matrix multiplication][flint10] exploit integer operations. | Constant polynomials are worth inlining. Clearing all denominators can increase intermediate bit lengths and change where work limits fire. That requires a separate proof and measurements. |

### What scales with the input

Small numerators and denominators occupy a fixed number of words. Their GCD still has data-dependent cost. The mixed case reduces a long numerator modulo a word in time linear in the number of limbs. Large cross-products cost a multiplication of their operand sizes and may allocate two temporary results. Equal big denominators permit a direct numerator comparison.

Dense polynomial convolution can visit the product of the coefficient counts. The verifier already skips zero terms and bounds degree. A sparse map is useful for multivariate support but has indexing, merging and allocation costs for short univariate expressions. Retaining the existing positive-degree representation also preserves the order in which work and coefficient limits are checked. The same argument applies to rational-function cancellation. Removing a factor from the represented expression must preserve the set of points excluded by the original denominator.

## Source identity and licensing

The [Rust engine](../../../src/rational.rs) is an independent implementation of mathematical identities. No external compiler, native backend, copied upstream source or new runtime dependency ships with it. The optional Blood experiment builds the original package in a private workspace and retains its license. The following licenses describe the files consulted at the indicated revisions.

| Project | Revision | License references |
| --- | --- | --- |
| anomalyco/blood, release and development | [f3fc22cb0bea][f3fc22cb0bea], [5da8133bb3ee][5da8133bb3ee] | [MIT][Blood-MIT-license] and [notices][Blood-notices] |
| anomalyco/blood-benchmarks | [0e90979cd3e1][0e90979cd3e1] | [MIT][Benchmark-MIT-license] and [notices][Benchmark-notices] |
| jkindrix/blood | [3ceccbd2d0a5][3ceccbd2d0a5] | [MIT][Kindrix-MIT] or [Apache-2.0][Kindrix-Apache] |
| num-rational | [4d55ad22ac86][numR] | [MIT][numRL0] or [Apache-2.0][numRL1] |
| num-bigint | [65330056d6c0][numB] | [MIT][numBL0] or [Apache-2.0][numBL1] |
| num-integer | [765fd9b3eb93][numI] | [MIT][numIL0] or [Apache-2.0][numIL1] |
| Malachite | [c5a1b57fe0c0][mal] | [LGPL-3.0-only][malL1] |
| GMP via alisw | [2bbd52703e5a][gmp] | [LGPL-3.0-or-later or GPL-2.0-or-later][gmpL3] |
| Rug | [53d8156b0e17][rug] | [LGPL-3.0-or-later][rugL2] |
| Julia | [6017ed2e6259][julia] | [MIT][juliaL0] |
| SymPy | [25840cae62b7][sympy] | [BSD-3-Clause][sympyL0] |
| SymEngine | [2450a9707c18][se] | [MIT and third-party terms][seL0] |
| FLINT | [8bc527284acd][flint] | [LGPL-3.0-or-later][flintL1] |

[Storage-and-normalization]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/rational/rational.blood#L12-L106
[Exact-extraction-and-equality]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/rational/rational.blood#L286-L309
[Hash-implementation]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/rational/rational.blood#L439-L454
[Sign-and-constructor-boundaries]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/rational/rational.blood#L140-L165
[Small-addition-implementation]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/rational/rational.blood#L565-L678
[Mixed-and-large-addition]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/rational/rational.blood#L698-L787
[Multiplication-cross-cancellation]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/rational/rational.blood#L790-L853
[Dispatch-and-division]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/rational/rational.blood#L875-L968
[Comparison-paths]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/rational/rational.blood#L311-L393
[Issue-#6051]: https://github.com/anomalyco/blood/issues/6051
[PR-#6712]: https://github.com/anomalyco/blood/pull/6712
[Small-dyadic-paths]: https://github.com/anomalyco/blood/blob/5da8133bb3ee86601ec3014e2dc6710f15f7132c/pkg/rational/rational.blood#L631-L689
[Large-dyadic/equal-denominator-paths]: https://github.com/anomalyco/blood/blob/5da8133bb3ee86601ec3014e2dc6710f15f7132c/pkg/rational/rational.blood#L831-L921
[Dyadic-regression-tests]: https://github.com/anomalyco/blood/blob/5da8133bb3ee86601ec3014e2dc6710f15f7132c/pkg/rational/diff_tests.blood#L594-L714
[Canonical-BigInt-and-cap]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/std/bigint.blood#L16-L60
[Multiplication-and-squaring]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/std/bigint/arith.blood#L151-L287
[Thresholds]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/std/bigint.blood#L26-L31
[Quotient-refinement]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/std/bigint/arith.blood#L305-L349
[Division-and-power]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/std/bigint/arith.blood#L497-L558
[Small-and-mixed-GCD]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/rational/gcd.blood#L206-L303
[Lehmer-driver-and-scratch-selection]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/rational/gcd.blood#L656-L892
[PR-#2848]: https://github.com/anomalyco/blood/pull/2848
[Rational-parser]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/rational/codec.blood#L139-L301
[Chunked-decimal-accumulation]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/std/bigint.blood#L405-L440
[Decimal-formatting]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/std/bigint.blood#L733-L754
[Issue-#6448]: https://github.com/anomalyco/blood/issues/6448
[PR-#926]: https://github.com/anomalyco/blood/pull/926
[Representation]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/decimal/decimal.blood#L52-L85
[Trailing-zero-normalization]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/decimal/decimal.blood#L394-L420
[Exact-division]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/decimal/arith.blood#L1640-L1689
[Geometry-types-and-numerical-conventions]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/math/README.md#L3-L29
[Fixed-size-matrix-layout]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/math/mat.blood#L132-L160
[Intrinsic-contracts]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/std/num.blood#L14-L103
[Dense-typed-arena]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/std/arena.blood#L219-L260
[Capacity-and-mutation-primitives]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/std/vec.blood#L21-L79
[Bounded-inlining]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/compiler/emit/inline_opt.blood#L1-L31
[Escaping-storage-analysis]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/compiler/llvm/home/escape.blood#L428-L454
[Allocation-and-constructor-tests]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/rational/rational_tests.blood#L15-L49
[Additional-allocation-assertions]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/rational/rational_tests.blood#L325-L352
[Independent-exact-reference]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/rational/diff_tests.blood#L225-L337
[Cross-verified-vectors]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/pkg/rational/diff_tests.blood#L441-L467
[Benchmark-methods]: https://github.com/anomalyco/blood-benchmarks/blob/0e90979cd3e180ba52350dc0aea21c9154237f90/METHODOLOGY.md#L1-L27
[Version-and-noise-disclosure]: https://github.com/anomalyco/blood-benchmarks/blob/0e90979cd3e180ba52350dc0aea21c9154237f90/README.md#L3-L29
[Compiler-pin]: https://github.com/anomalyco/blood-benchmarks/blob/0e90979cd3e180ba52350dc0aea21c9154237f90/.blood-version#L1
[Blood-release]: https://github.com/anomalyco/blood/releases/tag/v0.0.23
[Windows-prerequisites]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/docs/windows-bootstrap.md#L1-L27
[LLVM-release]: https://github.com/llvm/llvm-project/releases/tag/llvmorg-21.1.8
[Project-scope-and-limits]: https://github.com/jkindrix/blood/blob/3ceccbd2d0a57d43bf6d45a197fdc90d553eddf2/README.md#L7-L49
[Integer-arithmetic]: https://github.com/jkindrix/blood/blob/3ceccbd2d0a57d43bf6d45a197fdc90d553eddf2/stdlib/math.blood#L1-L61
[numR0]: https://github.com/rust-num/num-rational/blob/4d55ad22ac86ebbc4cb45d79a956e4a1f7af57d1/src/lib.rs#L132-L174
[numR2]: https://github.com/rust-num/num-rational/blob/4d55ad22ac86ebbc4cb45d79a956e4a1f7af57d1/src/lib.rs#L701-L790
[numR3]: https://github.com/rust-num/num-rational/blob/4d55ad22ac86ebbc4cb45d79a956e4a1f7af57d1/src/lib.rs#L343-L425
[numB1]: https://github.com/rust-num/num-bigint/blob/65330056d6c00def4c6cda78c87453f4c2a76913/src/big_digit.rs#L44-L90
[numI0]: https://github.com/rust-num/num-integer/blob/765fd9b3eb9397471d41b9f613e530f6d9d6383f/src/lib.rs#L872-L897
[numB5]: https://github.com/rust-num/num-bigint/blob/65330056d6c00def4c6cda78c87453f4c2a76913/src/biguint.rs#L239-L273
[numB6]: https://github.com/rust-num/num-bigint/blob/65330056d6c00def4c6cda78c87453f4c2a76913/src/biguint/multiplication.rs#L90-L167
[numB9]: https://github.com/rust-num/num-bigint/blob/65330056d6c00def4c6cda78c87453f4c2a76913/src/biguint/convert.rs#L91-L141
[mal1]: https://github.com/mhogrefe/malachite/blob/c5a1b57fe0c037c01783321531ad34d475a4601e/malachite-q/src/rational/mod.rs#L16-L60
[mal0]: https://github.com/mhogrefe/malachite/blob/c5a1b57fe0c037c01783321531ad34d475a4601e/malachite-nz/src/natural/mod.rs#L26-L99
[mal2]: https://github.com/mhogrefe/malachite/blob/c5a1b57fe0c037c01783321531ad34d475a4601e/malachite-q/src/rational/arithmetic/add.rs#L222-L257
[mal3]: https://github.com/mhogrefe/malachite/blob/c5a1b57fe0c037c01783321531ad34d475a4601e/malachite-q/src/rational/arithmetic/mul.rs#L175-L194
[mal4]: https://github.com/mhogrefe/malachite/blob/c5a1b57fe0c037c01783321531ad34d475a4601e/malachite-q/src/rational/arithmetic/square.rs#L81-L86
[mal8]: https://github.com/mhogrefe/malachite/blob/c5a1b57fe0c037c01783321531ad34d475a4601e/malachite-q/src/bin_util/demo_and_bench/rational/arithmetic/add.rs#L103-L123
[mal9]: https://github.com/mhogrefe/malachite/blob/c5a1b57fe0c037c01783321531ad34d475a4601e/malachite-q/tests/rational/arithmetic/mul.rs#L125-L167
[gmp0]: https://github.com/alisw/GMP/blob/2bbd52703e5af82509773264bfbd20ff8464804f/gmp-h.in#L2330-L2332
[gmp1]: https://github.com/alisw/GMP/blob/2bbd52703e5af82509773264bfbd20ff8464804f/mpq/canonicalize.c#L37-L60
[gmp2]: https://github.com/alisw/GMP/blob/2bbd52703e5af82509773264bfbd20ff8464804f/mpq/aors.c#L46-L98
[gmp3]: https://github.com/alisw/GMP/blob/2bbd52703e5af82509773264bfbd20ff8464804f/mpq/mul.c#L46-L99
[gmp4]: https://github.com/alisw/GMP/blob/2bbd52703e5af82509773264bfbd20ff8464804f/mpq/div.c#L112-L130
[gmp5]: https://github.com/alisw/GMP/blob/2bbd52703e5af82509773264bfbd20ff8464804f/mpq/cmp.c#L81-L138
[gmp6]: https://github.com/alisw/GMP/blob/2bbd52703e5af82509773264bfbd20ff8464804f/mpn/generic/gcd.c#L35-L54
[rug0]: https://gitlab.com/tspiteri/rug/-/blob/53d8156b0e174a200ebcdab42a5a4c64bd900b07/src/rational/arith.rs#L32-L73
[rug1]: https://gitlab.com/tspiteri/rug/-/blob/53d8156b0e174a200ebcdab42a5a4c64bd900b07/src/rational/small.rs#L27-L57
[rug2]: https://gitlab.com/tspiteri/rug/-/blob/53d8156b0e174a200ebcdab42a5a4c64bd900b07/src/rational/mini.rs#L35-L79
[julia0]: https://github.com/JuliaLang/julia/blob/6017ed2e625999b447b1815a758c51d09114781f/base/rational.jl#L9-L62
[julia2]: https://github.com/JuliaLang/julia/blob/6017ed2e625999b447b1815a758c51d09114781f/base/rational.jl#L417-L448
[julia3]: https://github.com/JuliaLang/julia/blob/6017ed2e625999b447b1815a758c51d09114781f/base/rational.jl#L482-L519
[julia4]: https://github.com/JuliaLang/julia/blob/6017ed2e625999b447b1815a758c51d09114781f/base/gmp.jl#L124-L143
[julia6]: https://github.com/JuliaLang/julia/blob/6017ed2e625999b447b1815a758c51d09114781f/test/rational.jl#L23-L71
[sympy0]: https://github.com/sympy/sympy/blob/25840cae62b70c4f3cd5ed6f534f0d377718a561/sympy/core/numbers.py#L1372-L1414
[sympy2]: https://github.com/sympy/sympy/blob/25840cae62b70c4f3cd5ed6f534f0d377718a561/sympy/external/pythonmpq.py#L56-L104
[sympy3]: https://github.com/sympy/sympy/blob/25840cae62b70c4f3cd5ed6f534f0d377718a561/sympy/external/pythonmpq.py#L210-L232
[sympy4]: https://github.com/sympy/sympy/blob/25840cae62b70c4f3cd5ed6f534f0d377718a561/sympy/external/pythonmpq.py#L276-L291
[se0]: https://github.com/symengine/symengine/blob/2450a9707c188f9d875e2f21147bad58efc79033/symengine/mp_class.h#L29-L70
[se1]: https://github.com/symengine/symengine/blob/2450a9707c188f9d875e2f21147bad58efc79033/symengine/rational.cpp#L63-L124
[se3]: https://github.com/symengine/symengine/blob/2450a9707c188f9d875e2f21147bad58efc79033/symengine/tests/basic/test_rational.cpp#L22-L55
[flint0]: https://github.com/flintlib/flint/blob/8bc527284acdccee3724a7a9bd7b371f1c1fa176/src/flint.h.in#L450-L478
[flint1]: https://github.com/flintlib/flint/blob/8bc527284acdccee3724a7a9bd7b371f1c1fa176/src/fmpq/add.c#L17-L75
[flint3]: https://github.com/flintlib/flint/blob/8bc527284acdccee3724a7a9bd7b371f1c1fa176/src/fmpq/mul.c#L26-L101
[flint7]: https://github.com/flintlib/flint/blob/8bc527284acdccee3724a7a9bd7b371f1c1fa176/src/fmpq_poly/canonicalise.c#L16-L43
[flint6]: https://github.com/flintlib/flint/blob/8bc527284acdccee3724a7a9bd7b371f1c1fa176/src/fmpq_poly/mul.c#L17-L62
[flint8]: https://github.com/flintlib/flint/blob/8bc527284acdccee3724a7a9bd7b371f1c1fa176/src/fmpq_poly/derivative.c#L17-L22
[flint9]: https://github.com/flintlib/flint/blob/8bc527284acdccee3724a7a9bd7b371f1c1fa176/src/fmpq_poly/integral.c#L124-L184
[flint10]: https://github.com/flintlib/flint/blob/8bc527284acdccee3724a7a9bd7b371f1c1fa176/src/fmpq_mat/mul_cleared.c#L18-L49
[f3fc22cb0bea]: https://github.com/anomalyco/blood/tree/f3fc22cb0beab5bef698feaf274a7d472deb61af
[5da8133bb3ee]: https://github.com/anomalyco/blood/tree/5da8133bb3ee86601ec3014e2dc6710f15f7132c
[Blood-MIT-license]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/LICENSE
[Blood-notices]: https://github.com/anomalyco/blood/blob/f3fc22cb0beab5bef698feaf274a7d472deb61af/THIRD-PARTY-NOTICES.md
[0e90979cd3e1]: https://github.com/anomalyco/blood-benchmarks/tree/0e90979cd3e180ba52350dc0aea21c9154237f90
[Benchmark-MIT-license]: https://github.com/anomalyco/blood-benchmarks/blob/0e90979cd3e180ba52350dc0aea21c9154237f90/LICENSE
[Benchmark-notices]: https://github.com/anomalyco/blood-benchmarks/blob/0e90979cd3e180ba52350dc0aea21c9154237f90/THIRD-PARTY-NOTICES.md
[3ceccbd2d0a5]: https://github.com/jkindrix/blood/tree/3ceccbd2d0a57d43bf6d45a197fdc90d553eddf2
[Kindrix-MIT]: https://github.com/jkindrix/blood/blob/3ceccbd2d0a57d43bf6d45a197fdc90d553eddf2/LICENSE-MIT
[Kindrix-Apache]: https://github.com/jkindrix/blood/blob/3ceccbd2d0a57d43bf6d45a197fdc90d553eddf2/LICENSE-APACHE
[numR]: https://github.com/rust-num/num-rational/tree/4d55ad22ac86ebbc4cb45d79a956e4a1f7af57d1
[numRL0]: https://github.com/rust-num/num-rational/blob/4d55ad22ac86ebbc4cb45d79a956e4a1f7af57d1/LICENSE-MIT
[numRL1]: https://github.com/rust-num/num-rational/blob/4d55ad22ac86ebbc4cb45d79a956e4a1f7af57d1/LICENSE-APACHE
[numB]: https://github.com/rust-num/num-bigint/tree/65330056d6c00def4c6cda78c87453f4c2a76913
[numBL0]: https://github.com/rust-num/num-bigint/blob/65330056d6c00def4c6cda78c87453f4c2a76913/LICENSE-MIT
[numBL1]: https://github.com/rust-num/num-bigint/blob/65330056d6c00def4c6cda78c87453f4c2a76913/LICENSE-APACHE
[numI]: https://github.com/rust-num/num-integer/tree/765fd9b3eb9397471d41b9f613e530f6d9d6383f
[numIL0]: https://github.com/rust-num/num-integer/blob/765fd9b3eb9397471d41b9f613e530f6d9d6383f/LICENSE-MIT
[numIL1]: https://github.com/rust-num/num-integer/blob/765fd9b3eb9397471d41b9f613e530f6d9d6383f/LICENSE-APACHE
[mal]: https://github.com/mhogrefe/malachite/tree/c5a1b57fe0c037c01783321531ad34d475a4601e
[malL1]: https://github.com/mhogrefe/malachite/blob/c5a1b57fe0c037c01783321531ad34d475a4601e/malachite-q/Cargo.toml
[gmp]: https://github.com/alisw/GMP/tree/2bbd52703e5af82509773264bfbd20ff8464804f
[gmpL3]: https://github.com/alisw/GMP/blob/2bbd52703e5af82509773264bfbd20ff8464804f/mpq/mul.c
[rug]: https://gitlab.com/tspiteri/rug/-/tree/53d8156b0e174a200ebcdab42a5a4c64bd900b07
[rugL2]: https://gitlab.com/tspiteri/rug/-/blob/53d8156b0e174a200ebcdab42a5a4c64bd900b07/Cargo.toml
[julia]: https://github.com/JuliaLang/julia/tree/6017ed2e625999b447b1815a758c51d09114781f
[juliaL0]: https://github.com/JuliaLang/julia/blob/6017ed2e625999b447b1815a758c51d09114781f/LICENSE.md
[sympy]: https://github.com/sympy/sympy/tree/25840cae62b70c4f3cd5ed6f534f0d377718a561
[sympyL0]: https://github.com/sympy/sympy/blob/25840cae62b70c4f3cd5ed6f534f0d377718a561/LICENSE
[se]: https://github.com/symengine/symengine/tree/2450a9707c188f9d875e2f21147bad58efc79033
[seL0]: https://github.com/symengine/symengine/blob/2450a9707c188f9d875e2f21147bad58efc79033/LICENSE
[flint]: https://github.com/flintlib/flint/tree/8bc527284acdccee3724a7a9bd7b371f1c1fa176
[flintL1]: https://github.com/flintlib/flint/blob/8bc527284acdccee3724a7a9bd7b371f1c1fa176/src/fmpq/add.c

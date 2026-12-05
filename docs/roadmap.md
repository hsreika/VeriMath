# Limitations and development priorities

VeriMath evaluates final answers within the [published mathematics contract](mathematics.md). An inconclusive verdict preserves the distinction between insufficient evidence and a proven difference. A model can repeat an incorrect stored key exactly. Agreement with the key alone cannot establish the correctness of either answer.

## Where evaluation stops

A missing domain can change an answer. Cancellation can remove a pole, a principal root can choose one branch, and a boxed component can belong to a larger expression. The verifier requires enough information to justify each definitive comparison. General proofs, unconstrained symbolic identities, arbitrary calculus, and answers whose meaning depends on an unstated convention remain outside the supported fragments. Resource exhaustion is reported separately. [Verdicts and mathematical domains](semantics.md)

## Selecting work

Use the development partition of a pinned dataset to identify recurring gaps. Record the examples, expected domain, plausible near misses and an independent way to check changed verdicts. Compare the proposed change against a pinned baseline on the same inputs. Review losses of coverage as well as gains. Broader coverage is valuable only when a rule can prove its verdicts within the resource limits.

Keep evaluation prompts separate from feature selection. Pin the engine revision before running the held-out protocol. Publish the population, partition fingerprint, decision and abstention counts, and scope of the independent check. The v0.2.0 evidence and reproduction procedure give a worked example. [Release evidence](../benchmarks/evidence/v0.2.0/README.md) · [Benchmark suites](../benchmarks/README.md)

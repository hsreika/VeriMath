import { createVerifier, verify, type Grade, type Verdict } from "verimath-node";

const result: Verdict = verify("#### 12", "A: 12", "gsm8k");
const decision: boolean | null = result.equivalent;
if (decision !== true) throw new Error(result.message);

const angle: Grade = createVerifier({ unit: "deg", requireUnit: true });
if (angle("60°", "(pi/3) rad").equivalent !== true) throw new Error("angle conversion");
if (angle("60°", "pi/3").equivalent !== null) throw new Error("missing unit");
const choice = createVerifier({ choices: "ABCDE", extraction: "completion" });
const count = createVerifier({ answerType: "count" });
if (count("20", "\\binom{6}{3}").equivalent !== true) throw new Error("binomial count");
if (verify("3", "\\binom{3}{2}").equivalent !== null) throw new Error("ambiguous column vector");
if (choice("B", "The correct answer is B").equivalent !== true) throw new Error("choice");

function checkNarrowing(v: Verdict): boolean | null {
    switch (v.status) {
        case "equivalent": { const decision: true = v.equivalent; return decision; }
        case "not_equivalent": { const decision: false = v.equivalent; return decision; }
        default: { const decision: null = v.equivalent; return decision; }
    }
}
if (checkNarrowing(choice("B", "I am unsure")) !== null) throw new Error("abstention");

// Compile these calls without executing them.
function invalidCalls() {
    // @ts-expect-error Answer strings preserve exact numbers.
    verify(1, "1");
    // @ts-expect-error The supported extraction policies are explicit.
    verify("1", "1", "last-number");
    // @ts-expect-error A choice question cannot also specify a measurement unit.
    createVerifier({ choices: "ABC", unit: "m" });
    // @ts-expect-error Requiring a unit needs a declared unit.
    createVerifier({ requireUnit: true });
    // @ts-expect-error Tolerances are exact decimal strings.
    createVerifier({ absTol: 0.1 });
}

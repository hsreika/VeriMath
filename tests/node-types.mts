import { createVerifier, inspect, verify, type Grade, type Inspection, type Verdict, type VerifierOptions } from "verimath";

const result: Verdict = verify("#### 12", "A: 12", "gsm8k");
const decision: boolean | null = result.equivalent;
if (decision !== true) throw new Error(result.message);

const angle: Grade = createVerifier({ unit: "deg", requireUnit: true });
if (angle("60°", "(pi/3) rad").equivalent !== true) throw new Error("angle conversion");
if (angle("60°", "pi/3").equivalent !== null) throw new Error("missing unit");
const choice = createVerifier({ choices: "ABCDE", extraction: "completion" });
const count = createVerifier({ answerType: "count" });
const complex = createVerifier({ answerType: "complex" });
if (complex("3+4i", "3-4i").equivalent !== false) throw new Error("imaginary component");
// @ts-expect-error Complex scalars do not take a free variable.
const wrongComplex: VerifierOptions = { answerType: "complex", variable: "i" };
const polynomial = createVerifier({ variables: "x,y" });
if (polynomial("x+y", "y+x").equivalent !== true) throw new Error("polynomial variables");
const dimensions = createVerifier({ assignments: "width,height" });
if (dimensions("width=3,height=4", "height=4,width=3").equivalent !== true) throw new Error("named dimensions");
// @ts-expect-error Named fields and multiple-choice labels are distinct rubrics.
const conflictingRules: VerifierOptions = { assignments: "x,y", choices: "AB" };
if (count("20", "\\binom{6}{3}").equivalent !== true) throw new Error("binomial count");
if (verify("3", "\\binom{3}{2}").equivalent !== null) throw new Error("ambiguous column vector");
if (choice("B", "The correct answer is B").equivalent !== true) throw new Error("choice");

const inspected: Inspection = inspect("t < 2/3", "t <= 2/3", { variable: "t" });
if (inspected.equivalent !== false || inspected.counterexample?.value !== "2/3"
    || !inspected.counterexample.in_actual) throw new Error("missing endpoint");
const excludedByKey: false = inspected.counterexample.in_expected;

function checkNarrowing(v: Verdict): boolean | null {
    switch (v.status) {
        case "equivalent": { const decision: true = v.equivalent; return decision; }
        case "not_equivalent": { const decision: false = v.equivalent; return decision; }
        default: { const decision: null = v.equivalent; return decision; }
    }
}
if (checkNarrowing(choice("B", "I am unsure")) !== null) throw new Error("abstention");

// Compile these calls without executing them.
function invalidCalls(inspection: Inspection) {
    if (inspection.equivalent !== false) {
        const noPoint: null = inspection.counterexample;
    }
    // @ts-expect-error Answer strings preserve exact numbers.
    verify(1, "1");
    // @ts-expect-error The supported extraction policies are explicit.
    verify("1", "1", "last-number");
    // @ts-expect-error A choice question cannot also specify a measurement unit.
    createVerifier({ choices: "ABC", unit: "m" });
    // @ts-expect-error A single-variable rubric and a polynomial variable list are separate declarations.
    createVerifier({ variables: "x,y", variable: "x" });
    // @ts-expect-error Requiring a unit needs a declared unit.
    createVerifier({ requireUnit: true });
    // @ts-expect-error Tolerances are exact decimal strings.
    createVerifier({ absTol: 0.1 });
}

import { verify, type Verdict } from "../dist/node/verimath.js";

const result: Verdict = verify("#### 12", "A: 12", "gsm8k");
const decision: boolean | null = result.equivalent;
if (decision !== true) throw new Error(result.message);

// @ts-expect-error Answer strings preserve exact numbers.
verify(1, "1");
// @ts-expect-error Each accepted extraction mode has an explicit definition.
verify("1", "1", "last-number");

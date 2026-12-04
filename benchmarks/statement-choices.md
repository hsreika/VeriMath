# Selecting a labelled statement

A single-choice answer may explicitly name the correct statement, proposition or conclusion. For example, `Thus, the correct proposition is \boxed{B}.` selects B when the question supplies an alphabet containing B. The same box after an arbitrary quantity heading still goes to review. Under the new headings an earlier visible option letter, a hypothetical example, a competing answer or an attached mathematical operation can make the selection ambiguous. An earlier explicit assertion about a different label also prevents an ordinary final answer from overwriting it. [27 labelled examples](../examples/statement-choices.jsonl) · [Recorded CLI session](../examples/statement-choices.cast)

## Development results

A screen of the 440,433 development generations found 221 abstentions with a single readable terminal choice box and one of these affirmative headings. The headings named a statement 92 times, a conclusion 87 times and a proposition 42 times. The final implementation made **14 additional decisions** on nine distinct prompts. They were all matches. Prior decisions were preserved. The development total rose from 218,596 to **218,610**. [Heading screen](statement-heading-screen.json) · [Replay counts and fingerprints](statement-choices-development.json) · [Independent choice reader and controls](choice_conclusions.py)

The reader extracted the stored label and terminal submission independently for each change. All 14 accepted their submitted label as a key, rejected a different in-alphabet label and abstained with a competing final declaration. We also checked the source mathematics for all nine prompts. The IDs below are prefixes of the normalized question hashes.

| Prompt | Source check | Option |
|---|---|---|
| 87d242846118bfb2 | $2^3<3^2$, $3^3>5^2$, $3^4<5^3$ and $5^4>8^3$ place $a<2/3<b<3/4<c$. | A |
| 293767cc0d1a99ba | The second quadrant has positive ordinate. Its absolute value is the distance 3 to the x-axis, giving $n=3$. | C |
| ccef43718b45e5ca | $\sqrt{j+1}-\sqrt{j}=1/(\sqrt{j+1}+\sqrt j)$ decreases with $j$. Thus $a>b>c$. | A |
| 8a7c6302f81264eb | $\sin t+\cos t$ increases between 14° and 16°. At 15° it equals $\sqrt6/2$, giving $a<c<b$. | D |
| 7402e2741b231eb5 | For real $m>1$, the rationalized denominator of $a$ is larger than that of $b$. Both are positive, so $a<b$. | C |
| 3f28952808517999 | $(-0.3)^0=1$ and $0.32<1<20.3$. | A |
| f9615072e7f4eeaf | $\ln5>1$ gives $\log_5 2<\ln2$. Also $\ln2<1<\sqrt2$. | A |
| 78044a7b15104ee2 | The period is $1,3,2,-1,-3,-2$ with sum zero. Index 100 is the fourth term after 16 full periods, giving $a_{100}=-1$ and $S_{100}=5$. | A |
| 3f8cb565759b65f3 | For equation $j$, the larger root is $(1+\sqrt{9-0.4/j})/2$, strictly increasing for $j=1,2,3$. | A |

## When the reasoning evaluates several options

On this branch, 105 remaining development abstentions across 97 prompts contain standalone judgments for every declared option, with one affirmed label matching the terminal box. Another 142 generations affirm several labels. In 14 generations the one affirmed label differs from the box. A judgment about a proposition's truth can differ from the submitted answer to a question that asks for the false proposition. These counts identify candidates for future work and contribute zero release decisions. [Screen, question counts, locators and binary hash](choice-table-screen.json) · [Classifier](choice_table_screen.py)

For example, c1752da2e18f4536 asks which statement about $f(x)=\\tfrac12\\sin(2x-\\pi/3)$ is **incorrect**. The response affirms B and submits A. B describes a symmetry axis through a minimum at $x=-\\pi/12$. A proposes a symmetry center at $(-\\pi/6,0)$, but $f(-\\pi/6)=-\\sqrt3/4$, so the point is off the graph. The source question explains why the two letters differ. In contrast, 25b811a915cad2 explicitly asks for the correct operation. Options A, B and C violate addition, squaring and multiplication rules for monomials. Option D uses $a^6/a^3=a^3$ wherever the quotient is defined.

## Timing and reproduction

On 32 short labelled submissions with shuffled arithmetic options, the new grader correctly accepted 16 and rejected 16. The previous development build and Math-Verify 0.9.0 with string extraction both abstained on all 32. The new grader's median was 2.2 µs and its p95 was 2.3 µs. [Focused measurements](statement-choices-timing.json) · [Benchmark driver](choice_conclusion_timing.py)

A separate sample used the first generation of 64 distinct declared-choice questions on each of four development shards, without filtering on the verdict. The two builds gave identical verdicts on all 256. Across four alternating fresh processes per build and seven timed sweeps per process, throughput was 80,174 pairs/s before and 82,413 pairs/s after. Median latency went from 11.50 to 11.10 µs and p95 from 21.80 to 20.95 µs. Peak process memory was about 34 MiB for both. [Sample hash, per-process measurements and status counts](statement-choices-context-timing.json) · [Sampling and timing code](choice_context_timing.py)

Build the previous wheel from commit 4e666f7 and install the candidate in a separate environment with the [pinned research dependencies and corpus](stable.md). Use a local untracked path for the changed submissions.

~~~sh
python -m verimath check-labels examples/statement-choices.jsonl
python -m pytest -q tests/test_choice_sentences.py
OLD_PYTHON benchmarks/choice_conclusions.py DATA --statement-screen --output headings.json
python benchmarks/choice_conclusions.py DATA --previous-python OLD_PYTHON --review LOCAL_CHANGES.jsonl --output development.json
python benchmarks/choice_conclusion_timing.py --framing statement --previous-python OLD_PYTHON --output focused.json
python benchmarks/choice_table_screen.py DATA --output table-screen.json
python benchmarks/choice_context_timing.py DATA --previous-python OLD_PYTHON --output context.json
~~~

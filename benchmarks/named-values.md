# Named scalar values in development abstentions

Of 440,433 original development generations, 4,340 still-abstaining responses had a non-choice key consisting of a named scalar assignment with an independently readable constant. In 872 of those responses the terminal box either assigned a value to the same parameter or appeared immediately after a heading that named it. The isolated values matched the reference 869 times and differed three times, across 486 distinct prompts in total. The production grader and the release coverage count are unchanged by this screen. [Development counts and locator digest](named-value-screen.json) · [Independent reader](named_value_screen.py)

The reader also inspected the visible calculation preceding each box for a single-parameter equation with integer affine expressions on both sides. It excluded assignments where either side was just the parameter. In 349 responses every qualifying equation with a unique solution gave the boxed value. In ten the equations disagreed with the box or with one another, and 513 had no such equation. Among the 349, 101 source questions mentioned parallelism or perpendicularity and ten had explicit numbered multipart markers. A statement in a student's derivation can embody an extra assumption, and a single solved value can omit another requested answer.

## Independent mathematical checks

- For two explicit two- or three-dimensional vectors with affine coordinates, the source reader checks all two-by-two minors for parallelism or the dot product for perpendicularity. It requires a unique rational parameter, nonzero vectors at that value, and a complete question in the supported forms. It solved 21 generations on 15 distinct prompts. Every source solution agreed with both the key and the box. Sixteen also had a consistent affine calculation in the response. For example, parallelism of (−1,2) and (x,4) requires −4−2x=0 and gives x=−2. [Source reader](named_vector_parameters.py) · [Counts and solution fingerprint](named-vector-parameters.json)
- Prompt `3a623e2493e8a52b` asks for the denominator $k$ of an ellipse with a focus at $(0,\\sqrt{2})$. This implies $k=a^2+2$ for any positive semiaxis $a$. The key gives 2, which would make the other semiaxis zero. The submitted value 4 gives a valid ellipse but the question does not determine it uniquely.
- The other two isolated mismatches have determinate answers. For `cf937064270f9b6a`, splitting the area at $\\tan x=a$ gives $T=1+a-\\sqrt{1+a^2}$. With $S=2$ and $S:T=3:1$, this gives $a=4/3$. For `0d245e8c1b7bc614`, the hyperbola's semiaxis ratio is $1/\\sqrt{m}=3$, giving $m=1/9$. The submitted values were 5/12 and 9, respectively.
- Prompt `19da2d324546eee6` asks for both a proof about the roots and a value of $k$. The quadratic factors as $(x-4)(x-k)$ for every real $k$. The reciprocal-sum condition gives $1/4+1/k=3/4$, hence $k=2$. The key contains only the assignment. Even a correct arithmetic witness for 2 cannot establish whether a response supplied the requested proof.

## Reproduce

Use the release-mode development wheel from `d39d0f1` and the [pinned dataset and partition](stable.md#openr1-all-questions-and-generations). The screen reads no held-out generations or upstream correctness labels. Keep the review file containing original questions and completions locally.

~~~sh
python benchmarks/named_value_screen.py DATA --review local-named-values.jsonl --output screen.json
python benchmarks/named_vector_parameters.py --review local-named-values.jsonl --screen screen.json --output vector-parameters.json
~~~

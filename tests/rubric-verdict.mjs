// Run the CLI example through either JavaScript distribution.
export function rubricVerdict(createVerifier, row) {
    const { extraction, choices, assignments, variables, variable, unit, answer_type: answerType,
        abs_tol: absTol, require_unit: requireUnit } = row;
    const grade = createVerifier({ extraction, choices, assignments, variables, variable, unit, answerType, absTol, requireUnit });
    const verdict = grade(row.expected, row.actual);
    if (verdict.side !== "expected" &&
        ["inconclusive", "parse_failure", "unsupported_expression"].includes(verdict.status)) {
        return "review";
    }
    return verdict.status;
}

"""Consumer-facing ordering, read-ahead, admission and exception behavior."""
from itertools import count

import pytest
from verimath import Verifier, verify_iter


def fields(result):
    return result.status, result.side, result.offset, result.message, result.witness


def test_one_pass_partial_and_early_stop():
    read = []

    def source():
        for i in count():
            read.append(i)
            yield "2", str(i)

    results = verify_iter(source(), batch_size=3)
    assert read == []
    assert next(results).equivalent is False and read == [0, 1, 2]
    assert [next(results).equivalent, next(results).equivalent] == [False, True]
    assert read == [0, 1, 2]
    assert next(results).equivalent is False and read == list(range(6))
    results.close()
    assert read == list(range(6))
    assert list(verify_iter(iter(()))) == []


def test_scalar_parity_across_input_and_byte_limits():
    g = Verifier(workers=4, extraction="gsm8k")
    regular = ("#### 1", "A: 1.00")
    # Each of these operands is valid UTF-8 and fits one operand's budget.
    # Repeating it crosses the native aggregate byte limit in a single row-count batch.
    long = ("1", "数" * 20_000 + "\nA: 1")
    huge = "x" * (8 * 1024 * 1024 + 1)
    pairs = [regular] * 4097 + [long] * 150 + [
        ("1", huge), ("invalid reference", huge), (huge, huge), ("1", "\ud800"),
        ("1", "A: 2"), ("1", "unmarked"), regular,
    ]
    actual = [fields(r) for r in verify_iter(iter(pairs), verifier=g, batch_size=4096)]
    assert actual == [fields(g.verify(a, b)) for a, b in pairs]


def test_source_failures_follow_the_valid_prefix():
    err = OSError("reader failed")
    def interrupted():
        yield "1", "1"
        raise err

    results = verify_iter(interrupted())
    assert next(results).equivalent is True
    with pytest.raises(OSError) as caught:
        next(results)
    assert caught.value is err

    for bad in ("ab", ("1",), ("1", None), 7):
        results = verify_iter(iter([("1", "2"), bad, ("3", "3")]))
        assert next(results).equivalent is False
        with pytest.raises(TypeError, match="row 2"):
            next(results)


def test_size_validation_precedes_consumption():
    def source():
        pytest.fail("invalid size read input")
        yield "1", "1"
    for size in (0, -1, 4097, 1.5, True):
        with pytest.raises(ValueError, match="batch_size"):
            next(verify_iter(source(), batch_size=size))

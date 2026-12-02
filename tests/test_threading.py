"""Contracts for sharing a verifier and submitting a concurrently changing list."""
from concurrent.futures import ThreadPoolExecutor
from itertools import cycle
from threading import Barrier, Event, Thread
from time import sleep

from verimath import VerificationError, Verifier, verify


def test_shared_prepared_keys_and_diagnostics():
    g = Verifier(cache_size=2, workers=1)
    key = g.prepare("1/2")
    keys = g.prepare_any(tuple(map(str, range(11))))
    barrier = Barrier(4)
    def check(lane):
        barrier.wait(timeout=20)
        for i in range(128):
            n = str((lane + i) % 11)
            assert g.verify(n, n).equivalent is True
            assert key.verify(".5").equivalent is True
            assert key.verify("1").equivalent is False
            index, result = keys.verify(n)
            assert (index, result.equivalent) == (int(n) + 1, True)
            result, point = g.inspect("x < 1", "x <= 1")
            assert result.equivalent is False and point.value == "1"
            assert verify("2", "\ud800").side == "actual"
    with ThreadPoolExecutor(4) as pool:
        list(pool.map(check, range(4)))


def test_batch_observes_one_list_snapshot():
    g = Verifier(workers=2)
    equal = [("1", "1")] * 48
    different = [("1", "2")] * 79
    too_many = [("2", "2")] * 4097
    pairs = equal.copy()
    start, stop = Event(), Event()

    def update():
        for rows in cycle((equal, different, too_many)):
            if stop.is_set():
                return
            pairs[:] = rows
            start.set()
            sleep(0)

    changer = Thread(target=update)
    changer.start()
    try:
        assert start.wait(timeout=10)
        for _ in range(256):
            try:
                answers = g.verify_batch(pairs)
            except VerificationError as error:
                assert (error.result.status, error.result.side, error.result.message) == (
                    "resource_limit_exceeded", "batch", "batch exceeds 4096 pairs")
            else:
                decisions = [r.equivalent for r in answers]
                assert decisions == [True] * len(equal) or decisions == [False] * len(different)
    finally:
        stop.set()
        changer.join(timeout=10)
    assert not changer.is_alive()

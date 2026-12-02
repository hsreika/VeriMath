"""Exact mathematical answer verification over the real line."""
from ._native import MembershipWitness, Prepared, PreparedAnswers, Result, VerificationError, Verifier, verify
from ._stream import verify_iter

__all__ = ["MembershipWitness", "Prepared", "PreparedAnswers", "Result", "VerificationError", "Verifier", "verify", "verify_iter"]

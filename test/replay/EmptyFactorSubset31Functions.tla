---- MODULE EmptyFactorSubset31Functions ----
\* A set of functions on SUBSET (1..31) into the empty set: TLC's enumerator builds the domain first and fails
\* (counting SUBSET of 31 elements overflows). ff01563 answered from the empty range.
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME [SUBSET (1..31) -> {}] = {}
====

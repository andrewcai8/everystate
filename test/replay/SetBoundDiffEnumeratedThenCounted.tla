---- MODULE SetBoundDiffEnumeratedThenCounted ----
\* A difference of a lazy \cup with duplicates enumerated by \E, then counted: \E converts nothing in TLC 1.7.4, so
\* counting builds the difference from the \cup's sides, duplicates too, and fails; this build's cache of the
\* enumerated elements, each once, does not stand for that.
EXTENDS Naturals, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == LET S == ((SUBSET (1..19)) \cup (SUBSET (1..19))) \ {{}} IN (\E e \in S : e = {1}) /\ Cardinality(S) > 0
====

---- MODULE SetBoundUnionLazyCupShared ----
\* UNION of SUBSET (1..16) \cup SUBSET (2..17), counted: TLC 1.7.4 keeps the \cup lazy (SetCupValue) and the UNION
\* too, whose enumerator walks the \cup's sides in turn, so the 2^15 subsets of 2..16 that both sides hold come twice
\* and their elements are added twice: 1,048,576 elements, past the bound, where the distinct subsets hold 802,816.
\* ba2df21, c3a504a and this round's first fixes answered.
EXTENDS Naturals, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == Cardinality(UNION ((SUBSET (1..16)) \cup (SUBSET (2..17)))) > 0
====

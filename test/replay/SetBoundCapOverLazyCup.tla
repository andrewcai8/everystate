---- MODULE SetBoundCapOverLazyCup ----
\* An intersection of a lazy \cup that holds SUBSET (1..19) twice with SUBSET (1..19), counted: SetCapValue's
\* enumerator walks the \cup with its duplicates, so TLC 1.7.4 adds 1,048,576 elements and fails. Every earlier build
\* answered (P_BC14).
EXTENDS Naturals, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == Cardinality(((SUBSET (1..19)) \cup (SUBSET (1..19))) \cap (SUBSET (1..19))) > 0
====

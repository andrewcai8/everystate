---- MODULE SetBoundNoBehaviourAfterPrint ----
\* A step builds a set of too many elements after a print: TLC 1.7.4 reports it with no behaviour, so none is
\* missing with no archive either, and nothing says one is.
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next ==
  \/ (x < 3 /\ x' = x + 1)
  \/ (x = 3 /\ PrintT("hit") /\ x' = {i % 2 : i \in 1..1000001})
====

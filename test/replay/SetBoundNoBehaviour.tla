---- MODULE SetBoundNoBehaviour ----
\* As SetBoundNoBehaviourAfterPrint, with no print: no new search is started for a behaviour that is not printed.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next ==
  \/ (x < 3 /\ x' = x + 1)
  \/ (x = 3 /\ x' = {i % 2 : i \in 1..1000001})
====

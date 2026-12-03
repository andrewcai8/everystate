---- MODULE SetBoundStepCacheWarm ----
\* As SetBoundStepCacheIntervalCollide, with 200 small sets first, so the step cache is warm when the large one
\* comes.
EXTENDS Naturals
VARIABLES x, y
Init ==
  \/ (x = 1..1000001 /\ y = 0)
  \/ (\E k \in 1..200 : x = {k} /\ y = 1)
  \/ (x = {i \in 1..1000000 : TRUE} /\ y = 1)
Next ==
  \/ (y = 1 /\ x' = x \cup {1000001} /\ y' = 0)
  \/ (y = 0 /\ UNCHANGED <<x, y>>)
====

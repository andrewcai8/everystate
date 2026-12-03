---- MODULE SetBoundStepCacheIntervalCollide ----
\* A step adds a 1,000,001st element to a set (x \cup {1000001}) of 1,000,000, which TLC 1.7.4 refuses as too many
\* elements, where the step cache tells the successor's fingerprint from the change (it equals the interval
\* another initial state holds): the cache refuses the change too, so the search fails there, with one worker and
\* with three.
EXTENDS Naturals
VARIABLES x, y
Init ==
  \/ (x = 1..1000001 /\ y = 0)
  \/ (x = {1} /\ y = 1)
  \/ (x = {i \in 1..1000000 : TRUE} /\ y = 1)
Next ==
  \/ (y = 1 /\ x' = x \cup {1000001} /\ y' = 0)
  \/ (y = 0 /\ UNCHANGED <<x, y>>)
====

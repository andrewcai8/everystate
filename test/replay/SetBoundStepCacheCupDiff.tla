---- MODULE SetBoundStepCacheCupDiff ----
\* x' = (x \cup {1000001}) \ {1000001} on a set of 1,000,000: the union fails in TLC 1.7.4 before the difference
\* takes the element out again; with the step cache warm by 200 small sets, the change is refused there too.
EXTENDS Naturals
VARIABLE x
Init ==
  \/ (\E k \in 1..200 : x = {k})
  \/ (x = {i \in 1..1000000 : TRUE})
Next == x' = (x \cup {1000001}) \ {1000001}
====

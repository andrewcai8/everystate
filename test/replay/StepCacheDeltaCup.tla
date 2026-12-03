---- MODULE StepCacheDeltaCup ----
\* As StepCacheDeltaExcept, the filter added to a set by \cup.
EXTENDS Naturals
VARIABLES x, s
Init == x = 0 /\ s = {}
Next == \/ (x = 0 /\ x' = 1 /\ s' = s \cup {{a \in SUBSET {1} : x' = 1}})
        \/ (x # 0 /\ UNCHANGED <<x, s>>)
====

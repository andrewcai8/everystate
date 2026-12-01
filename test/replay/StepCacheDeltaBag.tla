---- MODULE StepCacheDeltaBag ----
\* As StepCacheDeltaExcept, the filter added to a bag, where it is a key of the function: settled with the
\* step cache on, off and given to every unit.
EXTENDS Naturals, Bags
VARIABLES x, b
Init == x = 0 /\ b = <<>>
Next == \/ (x = 0 /\ x' = 1 /\ b' = b (+) SetToBag({{a \in SUBSET {1} : x' = 1}}))
        \/ (x # 0 /\ UNCHANGED <<x, b>>)
====

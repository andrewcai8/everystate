---- MODULE StepCacheDeltaBagRemoval ----
\* As StepCacheDeltaRemoval, the filter taken out of a bag by (-).
EXTENDS Naturals, Bags
VARIABLES x, y
Init == x = EmptyBag /\ y \in 1..5
Next == y' = y /\ x' = x (-) SetToBag({{a \in SUBSET (1..25) : x = EmptyBag}})
====

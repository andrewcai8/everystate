---- MODULE StepCacheDeltaRemoval ----
\* A filter taken out of a set (\), recorded by the step cache as a change: it is only compared with the
\* elements there, as TLC and the evaluation with the cache off do. With none there, it is never
\* enumerated (settling it built SUBSET (1..25), 33,554,432 sets).
EXTENDS Naturals
VARIABLES x, y
Init == x = {} /\ y \in 1..5
Next == y' = y /\ x' = x \ {{a \in SUBSET (1..25) : x = {}}}
====

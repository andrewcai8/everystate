---- MODULE IntervalSizeSubsetCrossEmpty ----
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = 0 /\ \A s \in SUBSET ({} \X (0..2147483647)) : s = {}
====
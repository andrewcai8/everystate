---- MODULE PrintErrorNestedToString ----
\* The predicate of F fails on its first element and calls ToString on the next: ToString of SUBSET F fails
\* where the first fails, and the inner ToString does not clear that error.
EXTENDS Naturals, TLC
ASSUME TLCSet(1, 0) /\ PrintT(<<">>", ToString(SUBSET {x \in SUBSET {1} : TLCSet(1, TLCGet(1) + 1) /\ IF TLCGet(1) = 1 THEN 1 = "boom" ELSE ToString(x) # ""})>>)
VARIABLE x
Init == x = 0
Next == x' = x
====

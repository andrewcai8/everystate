---- MODULE SetBoundLazyDiffPrinted ----
\* SUBSET (1..20) \ {{}} held in a state: TLC 1.7.4 fails building it, and prints the state as written, where its
\* print of the set fails the same way.
EXTENDS Naturals, FiniteSets, TLC
VARIABLE x
Init == x = (SUBSET (1..20)) \ {{}}
Next == x' = x
Inv == TRUE
====

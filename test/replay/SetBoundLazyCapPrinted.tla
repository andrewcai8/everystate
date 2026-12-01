---- MODULE SetBoundLazyCapPrinted ----
\* As SetBoundLazyDiffPrinted, for SUBSET (1..20) \cap SUBSET (1..20).
EXTENDS Naturals, FiniteSets, TLC
VARIABLE x
Init == x = (SUBSET (1..20)) \cap (SUBSET (1..20))
Next == x' = x
Inv == TRUE
====

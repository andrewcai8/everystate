---- MODULE SetBoundDomainBeforeRange ----
\* A set of functions whose domain and range print, compared with {}: TLC 1.7.4 builds the domain (`domain.toSetEnum()`),
\* then enumerates the range, and the set bound counts the functions only as they are built, after both, so the
\* domain prints first (a count of the set ahead of its enumeration asked the range first).
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == x' = x
Inv == [{e \in SUBSET {1} : PrintT(<<"d", e>>)} -> {e \in SUBSET {1} : PrintT(<<"r", e>>)}] # {}
====

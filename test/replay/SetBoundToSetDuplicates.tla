---- MODULE SetBoundToSetDuplicates ----
\* ToSet of a sequence of 1,000,001 ones: SequencesExt!ToSet(s) == {s[i] : i \in DOMAIN s}, built by adding every
\* value, duplicates too (no Java override in CommunityModules), so TLC 1.7.4 fails, after about half an hour.
\* c3a504a answered.
EXTENDS Naturals, SequencesExt
VARIABLE x
F == [i \in 1..1000001 |-> 1]
Init == x = 0
Next == x' = x
Inv == ToSet(F) = {1}
====

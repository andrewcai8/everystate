---- MODULE PrintEmptyDomainHugeRangeSubset ----
\* As PrintEmptyDomainHugeRange, under SUBSET: TLC prints {{}, {<< >>}}.
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME PrintT("VAL=" \o ToString(SUBSET [{} -> [SUBSET (1..25) -> {1}]]))
====

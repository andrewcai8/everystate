---- MODULE PrintSubsetEmptyHugeFunctionsSubset ----
\* As PrintSubsetEmptyHugeFunctions, under another SUBSET: TLC prints {{}, {{}}}.
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME PrintT("VAL=" \o ToString(SUBSET SUBSET [SUBSET (1..25) -> {}]))
====

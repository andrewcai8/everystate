---- MODULE PrintSubsetEmptyHugeFunctions ----
\* ToString of a product holding SUBSET of the functions from SUBSET (1..25) into {}: SUBSET counts that set
\* first (0) and gives {{}} without building it, so TLC prints {<<1, {}>>}. ff01563 refused it as a domain of
\* 33,554,432 elements.
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME PrintT("VAL=" \o ToString({1} \X SUBSET [SUBSET (1..25) -> {}]))
====

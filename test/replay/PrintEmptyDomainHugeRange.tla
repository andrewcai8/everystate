---- MODULE PrintEmptyDomainHugeRange ----
\* ToString of a product holding the functions on an empty domain into [SUBSET (1..25) -> {1}]: TLC prints {<<1,
\* << >>>>}, taking nothing from the range, which it only requires to be enumerable. ff01563 refused it as a
\* domain of 33,554,432 elements.
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME PrintT("VAL=" \o ToString({1} \X [{} -> [SUBSET (1..25) -> {1}]]))
====

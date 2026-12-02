---- MODULE SetBoundUnionSubsetCounted ----
\* Cardinality(UNION (SUBSET (1..18))): TLC 1.7.4 keeps the UNION lazy (UnionValue: SUBSET is no explicit set) and
\* counts it by building it, every element of every subset, duplicates too (size: `this.convertAndCache()`): it fails
\* at the 1,000,001st. c3a504a answered.
EXTENDS Naturals, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == Cardinality(UNION (SUBSET (1..18))) = 18
====

---- MODULE SetBoundUnionSubsetHeld ----
\* UNION (SUBSET (1..18)) held in a state: TLC 1.7.4 combines UNION eagerly only when the set and each of its
\* elements are explicit sets (UnionValue.union: `canCombine = (val instanceof SetEnumValue)`, then each element),
\* so it keeps this one lazy (UnionValue) and builds it to fingerprint the state by adding every element of every
\* subset, duplicates too (toSetEnum): it fails at the 1,000,001st of 2,359,296. c3a504a answered.
EXTENDS Naturals
VARIABLE x
Init == x = UNION (SUBSET (1..18))
Next == x' = x
====

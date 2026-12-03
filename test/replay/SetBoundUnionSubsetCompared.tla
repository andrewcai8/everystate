---- MODULE SetBoundUnionSubsetCompared ----
\* (UNION (SUBSET (1..18))) = (1..18): TLC 1.7.4 compares the lazy UNION by building it (UnionValue.equals:
\* `this.convertAndCache()`), with its duplicates, and fails at the 1,000,001st element. c3a504a answered.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == (UNION (SUBSET (1..18))) = (1..18)
====

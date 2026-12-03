---- MODULE SetEqSameProductPastBound ----
\* {S, S} for a product S of 1,001,000 tuples, counted: TLC 1.7.4 normalizes the set by comparing S with S
\* (SetOfTuplesValue.compareTo: `this.convertAndCache()`), which builds S and fails. c3a504a answered.
EXTENDS Naturals, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == LET S == (1..1000) \X (1..1001) IN Cardinality({S, S}) = 1
====

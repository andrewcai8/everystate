---- MODULE SetBoundUnionConvertedCupShared ----
\* The same \cup counted first: TLC 1.7.4 converts it (SetCupValue.size: `this.convertAndCache()`), so the UNION's
\* enumerator walks its 98,304 distinct subsets once each, 802,816 elements, and answers.
EXTENDS Naturals, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == LET S == (SUBSET (1..16)) \cup (SUBSET (2..17)) IN Cardinality(S) = 98304 /\ Cardinality(UNION S) = 17
====

---- MODULE EnumerateEmptyHugeProduct ----
\* A product with an empty factor after a huge one, enumerated by the search (a variable's fingerprint, \E,
\* the domain of a set of functions, SUBSET): empty, found without the huge factor enumerated, as TLC's
\* enumerator stops at the first factor with no element.
EXTENDS Naturals, FiniteSets
VARIABLES x, y
Init == x = 0 /\ y = (SUBSET (1..25)) \X {}
Next == /\ x < 2
        /\ x' = x + 1
        /\ y' = IF x = 0 THEN [(SUBSET (1..25)) \X {} -> {1, 2}] ELSE SUBSET ((SUBSET (1..25)) \X {})
        /\ ~\E t \in (SUBSET (1..25)) \X {} : TRUE
        /\ Cardinality([a : (SUBSET (1..25)), b : {}]) = 0
Inv == x < 2
====

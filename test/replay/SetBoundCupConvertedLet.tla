---- MODULE SetBoundCupConvertedLet ----
\* A lazy \cup of 600,000 tuples, 300,000 distinct, counted, then inside a larger \cup: counting it converts it
\* (SetCupValue.size: `this.convertAndCache()`), after which TLC 1.7.4 enumerates it as its 300,000 distinct elements
\* (elements(): `return this.cupSet.elements();`), so the larger one holds 800,000 and answers. c3a504a failed,
\* counting the duplicates again.
EXTENDS Naturals, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == LET S == ((1..300) \X (1..1000)) \cup ((1..300) \X (1..1000))
       IN Cardinality(S) = 300000 /\ Cardinality(S \cup ((1..500) \X (1..1000))) = 500000
====

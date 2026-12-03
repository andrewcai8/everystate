---- MODULE SettleFilterInProduct ----
\* A filter inside a product assigned in Init and in a step reads the state it was made in: the product
\* holds the filter's elements of that state (upstream's #3, for a filter that is a factor).
EXTENDS Naturals, FiniteSets
VARIABLES a, y
Init == a \in {TRUE, FALSE} /\ y = (1..2) \X {s \in SUBSET {1} : a}
Next == /\ a' = ~a
        /\ y' = [p : {s \in SUBSET {1} : a'}, q : 1..2]
Inv == Cardinality(y) = IF a THEN 4 ELSE 0
====

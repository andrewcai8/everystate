---- MODULE SettleViewHugeProducts ----
\* As SettleViewHugeCross, a filter as a field of a huge set of records, as the range of a huge set of
\* functions, and as the base of SUBSET inside a product.
EXTENDS Naturals
VARIABLES x, y
View == x
F == {a \in SUBSET {1} : x = 0}
Init == x = 0 /\ y = {}
Next == \/ (x = 0 /\ x' = 1 /\ y' = <<[p : SUBSET (1..25), q : F], [SUBSET (1..25) -> F], (SUBSET (1..25)) \X SUBSET F>>)
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
====

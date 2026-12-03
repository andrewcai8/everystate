---- MODULE SettleViewHugeSubset ----
\* As SettleViewHugeCross, SUBSET of a filter of 1,048,576 elements: the filter is enumerated, SUBSET of it
\* (too large to enumerate) is not.
EXTENDS Naturals
VARIABLES x, y
View == x
Init == x = 0 /\ y = {}
Next == \/ (x = 0 /\ x' = 1 /\ y' = SUBSET {a \in SUBSET (1..20) : x = 0})
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
====

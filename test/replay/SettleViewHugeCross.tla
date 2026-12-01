---- MODULE SettleViewHugeCross ----
\* A filter inside a huge product, assigned to a variable held out of the VIEW: the filter is enumerated
\* when assigned (its states would be gone by the time it is read), the product is not (TLC and 0.4.1 never
\* enumerate it here).
EXTENDS Naturals
VARIABLES x, y
View == x
Init == x = 0 /\ y = {}
Next == \/ (x = 0 /\ x' = 1 /\ y' = (SUBSET (1..25)) \X {a \in SUBSET {1} : x = 0})
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
====

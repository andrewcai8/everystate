---- MODULE SetEqEmptyRecordSetsFailingField ----
\* As SetEqEmptyProductsFailingFactor, for two sets of records (SetOfRcdsValue.equals).
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == ([a : {}, b : {e \in SUBSET {1} : 1 = "boom"}] = [a : {}, b : {1}])
====

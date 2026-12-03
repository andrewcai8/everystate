---- MODULE SetEqEmptyProductsPrintingFactor ----
\* As SetEqEmptyProductsFailingFactor, with a filter that prints: nothing prints.
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == x' = x
Inv == (({} \X {e \in SUBSET {1} : PrintT("EQ_LEAK") /\ TRUE}) = ({} \X {1}))
====

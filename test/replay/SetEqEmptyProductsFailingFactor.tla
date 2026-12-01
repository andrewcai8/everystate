---- MODULE SetEqEmptyProductsFailingFactor ----
\* Two products compared, each with an empty first factor, one with a filter that fails after it: TLC 1.7.4
\* (SetOfTuplesValue.equals) asks whether each is empty first, by its factors' first elements in turn, and two
\* empty products are equal, so the filter is never evaluated.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == (({} \X {e \in SUBSET {1} : 1 = "boom"}) = ({} \X {1}))
====

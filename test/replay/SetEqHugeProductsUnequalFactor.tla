---- MODULE SetEqHugeProductsUnequalFactor ----
\* Two products of 10^8 pairs that differ in a factor: TLC 1.7.4 compares the factors in turn and answers FALSE
\* without building either product (SetEqHugeProductsUnequalFactor.limit, .timeout).
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == ~(((1..10000) \X (1..10000)) = ((1..10000) \X (1..10001)))
====

---- MODULE SetEqHugeProductsUnequalArity ----
\* Two products of different arities, one of 2 * 10^8 triples: TLC 1.7.4 answers FALSE from their arities.
EXTENDS Naturals
VARIABLE x
Init == x = 0
Next == x' = x
Inv == ~(((1..2) \X (1..2)) = ((1..10000) \X (1..10000) \X (1..2)))
====

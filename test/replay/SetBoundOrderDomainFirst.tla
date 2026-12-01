---- MODULE SetBoundOrderDomainFirst ----
\* A set of functions whose domain and range print, compared with {}: TLC 1.7.4 evaluates the domain first,
\* then the range, and so does every path to the set bound's count.
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == x' = x
Inv == [{e \in 1..2 : PrintT(<<"d", e>>)} -> {e \in 1..2 : PrintT(<<"r", e>>)}] # {}
====

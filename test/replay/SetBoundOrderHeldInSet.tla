---- MODULE SetBoundOrderHeldInSet ----
\* A set holding a set of functions whose domain and range print, held in a state: settled at assignment in
\* TLC 1.7.4's order (domain, then range) before the state is fingerprinted and the set is built for it.
EXTENDS Naturals, TLC
VARIABLE x
Init == x = {[{e \in 1..2 : PrintT(<<"d", e>>)} -> {e \in 1..2 : PrintT(<<"r", e>>)}]}
Next == x' = x
====

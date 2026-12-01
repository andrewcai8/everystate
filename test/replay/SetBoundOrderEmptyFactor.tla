---- MODULE SetBoundOrderEmptyFactor ----
\* A product whose first factor prints, beside an empty one, compared with {}: the set bound counts it only
\* after TLC's enumeration has evaluated what it evaluates, in its order (TLC 1.7.4 prints the three lines).
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == x' = x
Inv == ({e \in 1..3 : PrintT(<<"p", e>>)} \X {}) = {}
====

---- MODULE Unserializable ----
\* A state past the first 1024 holds a set defined by a predicate, which cannot be serialized, and the
\* trace runs through states that are no longer held.
EXTENDS Naturals
VARIABLE x, s, step
Init == x \in 1..1500 /\ s = {} /\ step = 0
Next == step < 2 /\ step' = step + 1 /\ x' = x /\ s' = IF x = 1100 THEN {k \in 1..10 : k > 5} ELSE {x % 5, step}
Inv == ~(x = 1200 /\ step = 2)
====

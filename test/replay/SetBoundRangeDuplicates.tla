---- MODULE SetBoundRangeDuplicates ----
\* Range of a function of 1,000,001 values, all 1: Functions!Range(f) == {f[x] : x \in DOMAIN f}, which TLC 1.7.4
\* builds by adding every value, duplicates too (OPCODE_soa's `vals.addElement(val)`; CommunityModules has no Java
\* override of Range), so it fails at the 1,000,001st. c3a504a answered. (The function is a definition, which TLC
\* evaluates once and no behaviour prints. TLC takes more than two minutes on this, and up to half an hour on such
\* a Range applied in a step.)
EXTENDS Naturals, Functions
VARIABLE x
F == [i \in 1..1000001 |-> 1]
Init == x = 0
Next == x' = x
Inv == Range(F) = {1}
====

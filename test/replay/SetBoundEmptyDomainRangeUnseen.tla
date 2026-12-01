---- MODULE SetBoundEmptyDomainRangeUnseen ----
\* A set of functions on an empty domain whose range prints, compared: TLC 1.7.4 builds the domain, finds it empty and
\* only asks that the range be enumerable, so nothing prints.
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == x' = x
Inv == [{} -> {e \in SUBSET {1} : PrintT("RNG_LEAK") /\ TRUE}] = {<<>>}
====

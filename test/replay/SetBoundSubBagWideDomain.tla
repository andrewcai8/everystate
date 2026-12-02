---- MODULE SetBoundSubBagWideDomain ----
\* SubBag([a |-> 1, b |-> 1001]), 2,004 subbags: Bags.tla's RSB is defined on UNION {[S -> 1..Biggest] : S \in SUBSET
\* DOMAIN B}, which TLC 1.7.4 enumerates to test B's membership, normalizing it first and so building each [S ->
\* 1..1001], the largest of 1,002,001 functions: it fails ("TLC was unable to fingerprint" ... "Attempted to construct
\* a set with too many elements (>1000000)"). c3a504a and the build before this case answered.
EXTENDS Naturals, Bags, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == Cardinality(SubBag([a |-> 1, b |-> 1001])) > 0
====

---- MODULE PrintEmptyRangeHugeDomain ----
\* ToString of [D -> {}] with D a product of 1,001,000 tuples: TLC 1.7.4 prints a set of functions it can count as its
\* elements (`this.toSetEnum()`), whose enumerator first builds the domain (`domain.toSetEnum()`), so it fails though
\* there is no function. Every earlier build printed "{}" from the count and answered (P_CV17).
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == x' = x
Inv == ToString([((1..1000) \X (1..1001)) -> {}]) = "{}"
====

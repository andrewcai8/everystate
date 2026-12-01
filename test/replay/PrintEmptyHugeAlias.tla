---- MODULE PrintEmptyHugeAlias ----
\* An ALIAS holding a product with an empty factor after a huge one prints it as {}, enumerating nothing.
EXTENDS Naturals
VARIABLES x
Init == x = 0
Next == x = 0 /\ x' = 1
Inv == x # 1
Al == [x |-> x, big |-> (SUBSET (1..25)) \X {}]
====

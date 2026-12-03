---- MODULE EnumerateEmptyDomainRangeKinds ----
\* The functions on an empty domain into a set TLC holds as an enumerable kind (a record set, SUBSET, a product,
\* a filter, a union), each over Nat: TLC's enumerator takes nothing from the range and gives the one empty
\* function. Into Nat itself TLC fails (EnumerateEmptyDomainNat).
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME \E t \in [{} -> [a : Nat]] : TRUE
ASSUME \A t \in [{} -> SUBSET Nat] : t = <<>>
ASSUME \A t \in [{} -> Nat \X {1}] : t = <<>>
ASSUME \A t \in [{} -> {n \in Nat : n > 2}] : t = <<>>
ASSUME \A t \in [{} -> Nat \cup {"s"}] : t = <<>>
ASSUME \A t \in [([{1} -> {}]) \X (SUBSET Nat) -> SUBSET Nat] : t = <<>>
ASSUME PrintT("DONE")
====

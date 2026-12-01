---- MODULE SetBoundEmptyFieldNatHeld ----
\* As SetBoundEmptyFactorNatHeld, for [a : {}, b : Nat].
EXTENDS Naturals
VARIABLE x
Init == x = [a : {}, b : Nat]
Next == x' = x
====

---- MODULE AssumeRegisterAlias ----
EXTENDS Naturals, TLC, TLCExt
VARIABLE x
ASSUME TLCSet(1, TLCGetOrDefault(1, 0) + 1)
Init == x = 0
Next == x < 3 /\ x' = x + 1
Inv == x < 3
Alias == [x |-> x, reg |-> TLCGet(1)]
====

---- MODULE HelperMod ----
EXTENDS Naturals, TLC
Bump(k) == TLCSet(k, TLCGet(k) + 1)
Pick(S) == RandomElement(S)
====

---- MODULE StrSetBad ----
\* As StrSet, with an invariant the initial state breaks: "d" sits between longer strings in first-use order.
EXTENDS FiniteSets
VARIABLE s
Init == s = {"bb", "a", "ccc", "d", "ee"}
Next == \E x \in s : s' = s \ {x}
Inv == ~("d" \in s)
====

---- MODULE MixedVar ----
\* Strings and tuples held in a state variable (so TLC normalizes the set) and shrunk one element at a time.
VARIABLE s
Init == s = {"bb", <<"a">>, "ccc", "d", <<"q", "r">>}
Next == \E x \in s : s' = s \ {x}
Inv == <<"q", "r">> \in s => "d" \in s
====

---- MODULE MixedEq ----
VARIABLE x
Init == x = "none"
Next == x' \in {"none", <<"snap", "default">>}
Ok == x = "none" \/ x = <<"snap", "default">>
====

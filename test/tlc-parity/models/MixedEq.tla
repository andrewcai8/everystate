---- MODULE MixedEq ----
\* A variable that holds a string or a tuple, compared with both (send-routes before its None became a model
\* value). TLC 1.7.4 finds no error; TLC 1.8 refuses `<<"snap", "default">> = "none"`.
VARIABLE x
Init == x = "none"
Next == x' \in {"none", <<"snap", "default">>}
Ok == x = "none" \/ x = <<"snap", "default">>
====

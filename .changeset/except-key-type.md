---
"everystate": patch
---

`[f EXCEPT ![k] = v]` fails, as TLC does, when `k` is of another kind than the domain of `f`: a string, set, model value or boolean key for a function over integers or a tuple, and an integer key for a record or a function over strings, used to leave `f` unchanged and answer. A key of the right kind outside the domain still leaves `f` unchanged. `DOMAIN`, function application, `@@`, `:>` and `CHOOSE` already failed where TLC does; the parity grid now covers them (14,567 more comparisons recorded from TLC 1.7.4).

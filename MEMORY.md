# Memory per state

everystate used to hold every state it found, in full, until the search ended: 400 B to 3 KB a
state on large models. A model with 141 million states took 57 GB, and models that TLC finishes in
a 6 GB heap ran out of memory at 15.5 GB and at 62 GB. Now a state is held only until it has been
expanded. The states still to be expanded are held within a memory budget and spill to disk past
it, and a counterexample is rebuilt the way TLC rebuilds one. Verdicts, state counts, depth and
traces are unchanged.

## Where the bytes went

Measured with the `memstats` cargo feature: a counting allocator, and `EVERYSTATE_MEM_STATS=1`
prints the live heap bytes per level, split by structure. `-workers 4`. Before is the base commit
(875466d, everystate 0.4.1). After is this branch with `-frontier-mb 2048`.

| extsync-v4 `held` (4,368,726 states, liveness), bytes per state | before | after |
|---|---:|---:|
| fingerprint set | 46 | 23 |
| per-state vectors (window, parent, action; before also level and outdegree) | 46 | 31 |
| recorded graph (liveness) | 162 | 162 |
| serialized states in memory | 429 | 290 |
| states rebuilt as values for liveness | 2,390 | 0 |
| peak live heap | 12,807 MiB | 4,500 MiB |
| peak RSS | 12.5 GiB | 4.0 GiB |

| cross-owner `owner_sends`, bytes per state | before (3.97M states) | after (23.9M states) |
|---|---:|---:|
| fingerprint set | 25 | 17 |
| per-state vectors | 23 | 14 |
| serialized states in memory (the frontier, within the budget) | 1,164 | 89 |
| other (workers, caches, decoded states) | 5 | 63 |
| live heap | 4,616 MiB | 4,189 MiB |

Full states were the bulk: 96% of the live bytes on the safety row, and on the liveness row 62%
during the search and 90% once liveness had rebuilt them. After the change the frontier held in
memory stays within the budget and the workers' memory stays the same whatever the number of
states, so each further state costs its fingerprint-set slot and its vector entries, about 30
bytes.

## The design

- **Visited states.** Each state keeps a fingerprint-set slot (fingerprint and id, linear probing,
  at most three quarters full), its parent's id and the action that reached it. Its level comes
  from the first id of each level, since ids grow with the level in a breadth-first search.
  Outdegrees are kept as a histogram.
- **States held.** `Checker::states` is a window over ids `base..`. A state leaves it once it has
  been expanded. A state is held as a value or serialized in the `Queue` (src/queue.rs). The
  parallel search's states are always serialized there. The sequential search serializes the
  states it finds once those held as values would pass the budget.
- **Spill.** The queue holds batches of consecutive states. A batch closed while the batches in
  memory are over the budget goes to a temporary file, unlinked as soon as it is created. The
  batch is read back when the search reaches it, and a file is dropped once none of its batches is
  held, so the disk holds about what the frontier does. The budget is `-frontier-mb N`, by default
  a quarter of the memory available to the process (MemAvailable, capped by the cgroup limit). A
  parallel level is searched one batch at a time, so only one batch of the frontier has to be in
  memory.
- **Traces.** As TLC does, from the parent links. A state that is no longer held is rebuilt from
  its parent: the parent's successors in search order, the first one that is in the model and
  matches the state's fingerprints (below). That is the state the search found, so the trace is
  the same shortest one with the same states and actions. A rebuild prints, writes and runs nothing.
- **The same context.** A step taken again must be taken as the search took it. Init is
  enumerated by one function for the search and the rebuild (`search_init`, at level 0, which
  TLCGet("level") reads), and whether a state is in the model (constraints at the successor's
  level, action constraints at the parent's) is one function for the search loop, the workers and
  the rebuild. Every evaluation starts at call depth 0, and a failed one no longer leaves the depth
  raised (it did, so a trace rebuilt after an invariant failed deep in a recursion hit the
  recursion limit). The rebuild runs with the registers, TLCCache values, random generator and stop
  request as they were when the search started, after ASSUME, and then puts back what the search
  left (an invariant that sets TLCSet("exit", TRUE) no longer stops the rebuild's search).
- **The same state.** A rebuilt state must have the id in the fingerprint set. Under a VIEW or
  SYMMETRY that tells states apart by their view or orbit only, so each state also keeps the
  fingerprint of all its variables (8 bytes, in `Checker::full`, only for such models and only
  when states may be dropped), and a rebuilt state must match it too. Without one the fingerprint
  already covers every variable. That full fingerprint evaluates nothing (`known_word`): it reads
  scalars, explicit sets, intervals, lazy sets already enumerated and hashes already cached. A lazy
  set (SUBSET S, [D -> R], a set filter, a union over such sets) is enumerated when the
  specification first needs its elements, in that moment's context: a set filter reads the level and
  the registers and may print. Enumerating one the VIEW leaves out at discovery ran it in another
  context than 0.4.1 (wrong verdicts) and built sets the search never needs. A state holding a lazy
  set not enumerated yet has no full fingerprint, so it and every later state are kept; a rebuilt
  state that matches one holds the same evaluated values, so it prints as the search's state does.
- **If a rebuild fails anyway**, the trace comes from a new search that keeps every state and stops
  once it has found the last one needed (`rerun`): a state is dropped only once it has been
  expanded before anything order-dependent was evaluated, so up to there that search takes the same
  steps. It starts after ASSUME, which is not evaluated again. Its states are checked the same way. If that fails too (no known specification does), the
  verdict is reported without its trace and a line on standard error says why; never a wrong trace
  and never a panic. `EVERYSTATE_REBUILD=rerun` skips the rebuild, for testing the fallback.
- **Order-dependent specifications.** A rebuild must see what the search saw. Once the search
  evaluates something whose result depends on the order of exploration or on the outside world
  (TLCSet, TLCGet of a register or statistic, RandomElement, JavaTime, a file read, written or
  tested for, a command run), every state from then on is kept, and only states expanded before
  that are ever rebuilt. A file read counts because a later write, by the specification or anyone
  else, would change what a rebuild reads; a specification that reads a file in Init therefore
  keeps every state, as 0.4.1 did. ASSUME counts too: an ASSUME that sets a register, touches a
  file or runs a command keeps every state.
- **Liveness and `-dump`** need the whole graph, so they keep every state, serialized and spilled
  past the budget. They no longer rebuild every state as a value at the end of the search. Liveness
  decodes states through a table sized by the budget. When all decoded states fit, each is decoded
  once, as before. When they do not, memory stays within the budget and some states are decoded
  again.
- **Simulation and `conform`** keep their own paths (a behaviour at a time).
- `-workers N` gives the same ids, counts, traces and graph as one worker, as before.

## Measurements

### Large models

Modal xlarge copies (inside: `nproc` 2, `free` 12.7 GiB, no cgroup files; 0.4.1 reached 38.5 GB
in one, so the real limit is higher), `-workers 8`, run by `es-compare.ts` (verdict, states, wall
seconds, peak RSS in MiB from `getrusage`). Before is the pinned 0.4.1 binary. After is this branch's
release build with `-frontier-mb 2048`. "Spill" is the peak growth of the temporary filesystem.

| row | states | verdict | before RSS, s | after RSS, s | spill | bytes/state |
|---|---:|---|---:|---:|---:|---:|
| connector-leader `holder_one_leader` | 141,151,458 | pass | 57 GB (earlier run) | 8,003, 231 s | 0.94 GB | 404 → 59 |
| owner-effects `mind_live` (liveness) | 3,923,191 | pass | killed at 15.5 and 62 GB | 6,989, 246 s | 4.39 GB | > 15,800 → 1,868 |
| wa-live `design` (liveness) | 10,172,852 | pass | killed at 15.5 and 62 GB | 7,957, 372 s | 2.86 GB | > 6,100 → 820 |
| cross-owner `owner_sends` | 27,293,164 | pass | 38,502, 383 s | 3,562, 360 s | 2.18 GB | 1,479 → 137 |
| extsync-v4 `held` (liveness) | 4,368,726 | pass | 12,820, 85 s | 4,164, 96 s | 0 | 3,077 → 999 |
| extsync-v4 `held`, default budget | 4,368,726 | pass | | 8,605, 88 s | 0 | 2,065 |

Where both ran, the state counts and verdicts are the same. The "before" times and the "after"
times of a row come from the same copy, run one after the other. A liveness model under a small
budget decodes states again during the liveness check: extsync-v4 `held` takes 96 s at 2 GB and
88 s at the default budget, against 85 s before. On a 501,490-state liveness row of v4-postgres,
`-workers 4` on a shared 32-core host: 35.7 s and 1,739 MiB before; after, 23.4 s and 1,776 MiB at
the default budget, 36.3 s and 502 MiB at `-frontier-mb 256`, 49.8 s and 242 MiB at 64.

### Benchmark

`scripts/bench.mjs` models, release builds of the base and of this branch, one worker, median of 3,
both orders on the same Modal copy:

| model | base s | new s | new s (new first) | base s (new first) | RSS base / new MiB |
|---|---:|---:|---:|---:|---:|
| ACP_SB_TLC | 0.17 | 0.18 | 0.17 | 0.17 | 29 / 16 |
| StaleShrinkV6Wait2x | 0.16 | 0.16 | 0.16 | 0.16 | 29 / 17 |
| Barriers | 1.19 | 1.19 | 1.19 | 1.20 | 23 / 15 |
| SimpleRegular | 2.08 | 2.03 | 2.04 | 2.22 | 163 / 43 |
| Paxos | 0.39 | 0.40 | 0.40 | 0.39 | 52 / 50 |
| VoteProof | 3.46 | 3.41 | 3.46 | 3.45 | 18 / 15 |
| MCNanoMedium | 8.90 | 8.99 | 9.02 | 8.94 | 617 / 184 |
| MCBakery | 5.05 | 4.98 | 4.88 | 4.87 | 214 / 195 |
| MCLamportMutex | 6.53 | 6.18 | 6.11 | 6.41 | 533 / 83 |
| MCbtree | 7.30 | 7.18 | 7.22 | 7.26 | 195 / 45 |
| GameOfLife | 5.81 | 5.77 | 5.84 | 5.82 | 37 / 36 |

The largest slowdown is 1% (MCNanoMedium). Counts agree on every model.

### Same results

The whole output of a run (verdict, counts, depth, outdegree, every trace state and action), apart
from times, is byte-identical between the base and this branch:

- tlaplus/Examples, the 149 exhaustive-search models up to 30 s: 149 of 149, at one worker, at
  `-workers 4` with the parallel search forced on and `-frontier-mb 0` (every batch but the oldest
  spills), and at one worker with `-frontier-mb 0`. The manifest check (`npm run
  conformance:examples`, 5 s) gives 121 of 122 for both, the one failure being EWD998ChanTrace,
  whose trace file the checkout lacks.
- TLC's test-model directory, 423 configurations: identical on every one the base finishes within
  60 s (418 or 419 per configuration, the same three configurations).
- The pstack statechart corpus: 33 of 33.
- 157 rows of the Minds formal suite (134 violating rows, two per promise, and 23 larger passing
  rows), in the same configurations.
- `npm test`: 42 of 42, community fixtures 21 of 21, workers 27 of 27.

## Exact traces (review round 1)

A review found traces that the rebuild got wrong or could not take: under a VIEW, Init reading
TLCGet("level") printed states no behaviour has (the rebuild ran Init at level 1, the search at
0), and without a VIEW the same mismatch panicked; a file read before the specification wrote
it, and JavaTime in Init, did the same; a failed recursion left the call depth raised, so the
rebuild of a recursive Init hit the recursion limit; a liveness search with no state panicked.
The design changes are in "The same context", "The same state" and "If a rebuild fails anyway"
above. `test/replay.mjs` (in `npm test`) runs those cases and the review's suite with one worker,
`-frontier-mb 0`, 4 workers and the rerun, against what 0.4.1 printed; its eight repros fail on
c667a51 and pass now.

Measured again after the fix (Modal xlarge copy, `-workers 8`, `-frontier-mb 2048`, two runs
each, alternating; c667a51 is the branch before the fix):

| row | states | c667a51 RSS MiB, s | now RSS MiB, s | bytes/state now |
|---|---:|---:|---:|---:|
| extsync-v4 `held` (liveness) | 4,368,726 | 4,163 / 4,188, 101 / 78 | 4,165 / 4,168, 82 / 82 | 1,000 |
| cross-owner `owner_sends` | 27,293,164 | 3,567 / 3,561, 275 / 279 | 3,547 / 3,566, 269 / 267 | 136 |
| send-once `person_gmail` (VIEW) | 1,502,697 | 349 / 353 | 349 / 352 | 244 |
| send-once `gpt_mail_legacy` (VIEW) | 2,614,770 | 495 / 480 | 498 / 500 | 200 |

The full fingerprints cost 8 bytes a state under a VIEW or SYMMETRY (up to twice that while
their vector grows) and nothing otherwise. Benchmark models, one worker, median of 3, both orders,
twice (Modal copy): every model within 1.5% of 0.4.1 and of c667a51; MCNanoMedium, the one with a
VIEW, is 1.4% slower than c667a51 (hashing every new state's variables once more) and the same as
0.4.1.

Whole outputs again byte-identical to 0.4.1, apart from times:

- tlaplus/Examples (149 models up to 30 s): 149 of 149 at one worker, at `-frontier-mb 0`, at
  `-workers 4 -frontier-mb 0` with the parallel search forced on (against 0.4.1 at `-workers 4`),
  and with `EVERYSTATE_REBUILD=rerun`.
- TLC's test-model directory (423 configurations, 60 s): 418 or 419 identical per configuration;
  the rest are a model 0.4.1 runs out of memory on that now runs to the time limit
  (InfiniteStateSpace), a model both run out of memory on at different allocation sizes
  (Github710b), three both time out on, and EWD840 at `-workers 4 -frontier-mb 0`, which takes
  3 min 24 s here and on c667a51 (53 s at the default budget, 55 s at `-frontier-mb 16`).
- 164 Minds formal rows (134 violating, two per promise, and 30 larger passing ones) at one
  worker, `-frontier-mb 0`, `-workers 4 -frontier-mb 0` and (violating rows) the rerun: 626 of 626.
  The four largest violating rows of send-once, the promise with a VIEW (1.3 to 3.2 million
  states), at one worker, `-frontier-mb 0`, `-workers 4` and the rerun: 16 of 16, the two
  largest compared without their once-a-minute progress lines.
- `scripts/fuzz-specs.mjs`, 300 random specifications: 298 identical (2 time out on both) at one
  worker, `-frontier-mb 0` and the rerun. The pstack statechart corpus: 33 of 33.
- `npm test`: 42 of 42, community fixtures 21 of 21, workers 27 of 27, replay 17 of 17.

## Exact verdicts (review round 2)

A second review found two defects the first round's fixes brought in:

- **The full fingerprint enumerated lazy sets.** It was taken with `value_word`, which enumerates
  a lazy set and caches its elements. On a variable the VIEW leaves out, 0.4.1 never enumerated
  the set at discovery, so a set filter's predicate ran at level 1 instead of when the
  specification first asked for its elements, at another level and with other registers. Verdicts
  went wrong both ways: `y = {s \in SUBSET {1} : TLCGet("level") = 1}` with `Inv == x = 2 => y =
  {{}, {1}}` was reported as passing where TLC and 0.4.1 report Inv violated, and a filter that
  sets a register failed an invariant that 0.4.1 passes. A filter's PrintT printed before the
  search instead of with the trace, and SUBSET (1..22) took 1.2 GB where 0.4.1 takes 8 MB. Now the
  full fingerprint evaluates nothing ("The same state" above).
- **The exact fallback re-ran ASSUME and ran in the search's final context.** `rerun` evaluated
  ASSUME again: a TLCSet there counted twice (an ALIAS printed the register as 2), an ASSUME that
  read its register back, or a file the search had since overwritten, failed and the trace was
  lost, and an IOExec ran its command twice. It also ran with the registers and the stop request as
  the search left them: an invariant that set TLCSet("exit", TRUE) stopped it before it found the
  states. Now the order-dependence flag is cleared before ASSUME, the rebuild runs in the context
  saved after ASSUME, the rerun starts after ASSUME, and the muted host runs no command ("The same
  context", "If a rebuild fails anyway" and "Order-dependent specifications" above).

Looked at for the same kind of defect, the rebuild and the full fingerprint evaluate only what the
search evaluated on the same states, at the same level and in the same context: Init, the
successors of a rebuilt state, the constraints, and the VIEW or symmetry fingerprint. The queue,
the workers, `-dump` and liveness serialize and decode states structurally (a set filter is never
serialized, so a state holding one is held as a value) and size them without enumerating. A state
decoded from the queue has lost the elements its lazy sets had cached, so a big SUBSET held in
serialized states is enumerated again where 0.4.1 enumerated it once: the same values, more time.
Under EVERYSTATE_CACHE_STATS the step statistics count the rebuild's evaluations too.

`test/replay.mjs` runs 13 more cases (30 in all), with 3 workers instead of 4, compares what a case
writes to `side.log`, and runs a case with a `<Case>.limit` file in that much address space on
Linux (ViewSubsetHuge: 3 GB, in which dab87ae, the branch before this round, runs out of memory).
All 13 fail on dab87ae; the earlier 17 still pass.

Measured again (Modal xlarge copy, `-workers 8`, `-frontier-mb 2048`, dab87ae and now alternating,
two runs each); no row with a VIEW falls back to keeping every state:

| row | states | dab87ae RSS MiB, s | now RSS MiB, s | bytes/state now |
|---|---:|---:|---:|---:|
| cross-owner `owner_sends` | 27,293,164 | 3,543 / 3,547, 371 / 361 | 3,544 / 3,545, 360 / 361 | 136 |
| send-once `person_gmail` (VIEW) | 1,502,697 | 349 / 352, 10.4 / 10.3 | 353 / 353, 10.4 / 10.4 | 246 |
| send-once `gpt_mail_legacy` (VIEW) | 2,614,770 | 491 / 499, 21.3 / 21.3 | 491 / 497, 21.4 / 21.4 | 198 |

Benchmark, one worker, median of 3, both orders: MCNanoMedium (VIEW) 13.11 / 13.14 s against
dab87ae and 188 MiB in all runs (615 MiB for 0.4.1); MCbtree, MCBakery and MCLamportMutex within
1% of dab87ae and of 0.4.1.

Whole outputs again byte-identical to 0.4.1, apart from times: tlaplus/Examples 149 of 149 at one
worker, `-frontier-mb 0`, `-workers 4 -frontier-mb 0` and the rerun; TLC's test-model directory
419, 418, 418 and 419 of 423 in those four ways, the rest the same models as in round 1; 134 violating
Minds rows at one worker, `-frontier-mb 0`, `-workers 4 -frontier-mb 0` and the rerun, 536 of
536, and 30 passing rows at the first three, 90 of 90; send-once's four largest violating rows in
four ways, 16 of 16. `npm test`: 42 of 42, community fixtures 21 of 21, workers 27 of 27, replay
30 of 30. At most eight tlaplus/Examples modules (a grep of their ASSUME lines) have an ASSUME
that evaluates something order-dependent; those now keep every state, as 0.4.1 did. No Minds
model has one.

A budget of a few megabytes makes small batches: `-frontier-mb 0` (every batch but the oldest
spills, for testing) searches a parallel level 4 KB at a time. Spill files go to `TMPDIR`; on a
tmpfs they take memory as well.

## How to reproduce

```sh
cargo build --profile profiling --features memstats --target-dir target-mem
EVERYSTATE_MEM_STATS=1 target-mem/profiling/everystate -frontier-mb 2048 -workers 4 -config M.cfg M.tla
EVERYSTATE_PAR_DEBUG=1 everystate -frontier-mb 0 -workers 4 ...   # the summary line counts spilled bytes
RS=base/everystate RS2=new/everystate node scripts/bench.mjs --skip tlc,wasm,node,bun   # two builds, back to back
node test/replay.mjs --bin target/release/everystate   # traces of dropped states against 0.4.1's
node test/replay.mjs --update --bin <0.4.1 binary>     # rewrite the expected outputs (0.4.1 rejects -frontier-mb)
```

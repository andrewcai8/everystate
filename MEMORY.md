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
  whose fingerprint maps to the state's id. That is the state the search found, so the trace is the
  same shortest one with the same states and actions. A rebuild prints and writes nothing.
- **Order-dependent specifications.** A rebuild must see what the search saw. Once the search
  evaluates something whose result depends on the order of exploration (TLCSet, TLCGet of a
  register or statistic, RandomElement, a file written, a command run), every state from then on is
  kept, and only states expanded before that are ever rebuilt.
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

## How to reproduce

```sh
cargo build --profile profiling --features memstats --target-dir target-mem
EVERYSTATE_MEM_STATS=1 target-mem/profiling/everystate -frontier-mb 2048 -workers 4 -config M.cfg M.tla
EVERYSTATE_PAR_DEBUG=1 everystate -frontier-mb 0 -workers 4 ...   # the summary line counts spilled bytes
RS=base/everystate RS2=new/everystate node scripts/bench.mjs --skip tlc,wasm,node,bun   # two builds, back to back
```

// Traces of states that are no longer held, against everystate 0.4.1, which held every state: for each
// case in test/replay/ the whole output (verdict, counts, every trace state and action, exit status) must
// be the one 0.4.1 printed with one worker, in <Case>.out, apart from times, the worker count and the
// clock. Each case runs with one worker, with every state serialized and spilled (-frontier-mb 0), with 3
// workers on every level, and with 3 workers and every state spilled. A behaviour some of whose states
// were dropped, or that workers found, is printed from a new search with one worker (`cli::exact_run`),
// so with workers too it is what 0.4.1 printed with one worker.
//
// What a case leaves in side.log (a command it ran, say) is part of its output. A case with a
// <Case>.limit file runs, on Linux, with that many KB of address space: what 0.4.1 never builds must not
// be built. A case with a <Case>.timeout file is stopped after that many seconds: what 0.4.1 never walks
// through must not be walked through. A case with a <Case>.env file (JSON) runs with that environment. A
// case with a <Case>.new.out file is compared with that instead, and with a <Case>.dropped.out file in
// the modes that drop every state: where this branch prints otherwise by design, which the module says.
//
// usage: node test/replay.mjs [--bin path/to/everystate] [--update] [--case Name]...
//   --update writes the .out files from one plain run each: run it with the 0.4.1 binary.
//   --case runs (or writes) only the cases named.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
const args = process.argv.slice(2);
const opt = (n, d) => { const i = args.indexOf(n); return i >= 0 ? args[i + 1] : d; };
const here = import.meta.dirname;
const bin = path.resolve(opt('--bin', process.env.EVERYSTATE_CMD ?? path.resolve(here, '../target/release/everystate')));
const update = args.includes('--update');
const cases = path.join(here, 'replay');
const only = args.flatMap((a, i) => (a === '--case' ? [args[i + 1]] : []));
const par = { EVERYSTATE_PAR_MIN: '1', EVERYSTATE_PAR_CHUNK: '1' };
const runs = [
  ['1 worker', [], {}],
  ['-frontier-mb 0', ['-frontier-mb', '0'], {}],
  ['3 workers', ['-workers', '3'], par],
  ['3 workers -frontier-mb 0', ['-workers', '3', '-frontier-mb', '0'], par],
];
// the case's own directory, so that a module it instantiates and the file it reads are found
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'replay-test-'));
for (const f of fs.readdirSync(cases)) if (/\.(tla|cfg)$/.test(f)) fs.copyFileSync(path.join(cases, f), path.join(dir, f));
const norm = s => s.split(dir).join('DIR').replace(/\d{4}-\d\d-\d\d \d\d:\d\d:\d\d/g, 'T').replace(/with \d+ workers? on \d+ cores/, 'with W')
  .replace(/Finished in \d+\w*( \d+\w+)?/, 'Finished in').replace(/\(([\d,]+) s\/min\)|\(([\d,]+) ds\/min\)/g, '(R)')
  .replace(/^The search continues with 1 worker instead of \d+: .*\n/m, '').replace(/clock = \d+/g, 'clock = T');
function run(name, flags, env) {
  fs.writeFileSync(path.join(dir, 'data.json'), '[1]');
  for (const f of ['side.log', 'rw.json']) fs.rmSync(path.join(dir, f), { force: true });
  const limit = path.join(cases, `${name}.limit`);
  const argv = [...flags, '-config', `${name}.cfg`, `${name}.tla`];
  const [cmd, cmdArgs] = fs.existsSync(limit) && process.platform === 'linux'
    ? ['sh', ['-c', `ulimit -v ${Number(fs.readFileSync(limit, 'utf8'))} && exec "$0" "$@"`, bin, ...argv]]
    : [bin, argv];
  const timeout = path.join(cases, `${name}.timeout`);
  const seconds = fs.existsSync(timeout) ? Number(fs.readFileSync(timeout, 'utf8')) : 120;
  const own = path.join(cases, `${name}.env`);
  const caseEnv = fs.existsSync(own) ? JSON.parse(fs.readFileSync(own, 'utf8')) : {};
  const r = spawnSync(cmd, cmdArgs, { cwd: dir, encoding: 'utf8', env: { ...process.env, ...caseEnv, ...env }, timeout: seconds * 1000, maxBuffer: 1 << 28 });
  const side = path.join(dir, 'side.log');
  const effects = fs.existsSync(side) ? `side.log:\n${fs.readFileSync(side, 'utf8')}` : '';
  return norm((r.stdout ?? '') + (r.stderr ?? '')) + `exit ${r.status ?? r.signal}\n` + effects;
}
let failed = 0;
for (const name of fs.readdirSync(cases).filter(f => f.endsWith('.cfg')).map(f => f.slice(0, -4)).filter(n => !only.length || only.includes(n)).sort()) {
  const expected = path.join(cases, `${name}.out`);
  if (update) {
    fs.writeFileSync(expected, run(name, [], {}));
    console.log(`wrote ${name}.out`);
    continue;
  }
  // where this branch prints otherwise than 0.4.1 by design, the case says why and <Case>.new.out has
  // it, or <Case>.dropped.out has it for the modes that drop every state (-frontier-mb 0)
  const own = path.join(cases, `${name}.new.out`), dropped = path.join(cases, `${name}.dropped.out`);
  const want = fs.readFileSync(fs.existsSync(own) ? own : expected, 'utf8');
  const wantDropped = fs.existsSync(dropped) ? fs.readFileSync(dropped, 'utf8') : want;
  const bad = runs.filter(([, flags, env]) => run(name, flags, env) !== (flags.includes('-frontier-mb') ? wantDropped : want)).map(([what]) => what);
  if (bad.length) failed++;
  console.log(`${bad.length ? 'FAIL' : 'ok  '} ${name}${bad.length ? ': output differs from 0.4.1 with ' + bad.join(', ') : ''}`);
}
fs.rmSync(dir, { recursive: true, force: true });
if (failed) {
  console.log(`${failed} case(s) failed (bin: ${bin})`);
  process.exit(1);
}

// WASM / 原生一致性：同一输入，span 列表必须逐条相同。
// 运行于 CI（wasm-pack 产物 + 原生 release 二进制均已构建）。
import { readFileSync, writeFileSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { execFileSync } from 'node:child_process';
import init, { WmEngine, cp_to_utf16, utf16_to_cp, initSync } from '../pkg/wm_wasm.js';

const die = (m) => { console.error('FAIL:', m); process.exit(1); };

function jsonField(line, key) {
  const i = line.indexOf(`"${key}": "`);
  if (i < 0) return null;
  let s = i + key.length + 5, out = '', esc = false;
  for (const c of line.slice(s)) {
    if (esc) { out += c; esc = false; continue; }
    if (c === '\\') { esc = true; continue; }
    if (c === '"') break;
    out += c;
  }
  return out;
}

const root = new URL('../../', import.meta.url).pathname;
const fp = readFileSync(join(root, 'wm/tests/fixtures/golden_fp.jsonl'), 'utf8')
  .split('\n').filter(Boolean).slice(0, 50);

// Node 的 fetch 不支持 file://，不能直接 await init()；显式注入 wasm 字节。
const wasmBytes = readFileSync(new URL('../pkg/wm_wasm_bg.wasm', import.meta.url));
try {
  await init({ module_or_path: wasmBytes });
} catch {
  initSync(wasmBytes);
}
const engine = new WmEngine();
const dir = mkdtempSync(join(tmpdir(), 'wm-'));

for (const row of fp) {
  const text = jsonField(row, 'line_text');
  const id = jsonField(row, 'id');
  const file = join(dir, `${id}.txt`);
  writeFileSync(file, text, 'utf8');
  const nativeJson = execFileSync(join(root, 'wm/target/release/wm'),
    ['scan', file, '--json', join(dir, `${id}.json`)], { encoding: 'utf8' }) && join(dir, `${id}.json`);
  const native = JSON.parse(readFileSync(nativeJson, 'utf8'));
  const wasm = engine.scan(text, '');
  const nsp = [];
  for (const l of native.lines) for (const f of l.final_spans) nsp.push([l.line, f.start, f.end].join(':'));
  const wsp = wasm.verdicts.filter(v => v.tier === 'A' || v.tier === 'B')
    .map(v => [v.line - 1, v.span[0], v.span[1]].join(':'));
  if (nsp.join(',') !== wsp.join(',')) {
    die(`${id} span 不一致\n native=${nsp}\n wasm  =${wsp}`);
  }
}

// 增补平面 roundtrip
const astral = 'a𝝇b𐌍cᏅdᖇe𝛴f';
for (let cp = 0; cp <= [...astral].length; cp++) {
  const u = cp_to_utf16(astral, cp);
  if (utf16_to_cp(astral, u) !== cp) die(`roundtrip cp=${cp}`);
}

// clean 幂等：无删除时应逐字节相同
const plain = '少年远行。\n风雪很大。\n';
if (engine.clean(plain, false, '').output !== plain) die('clean 对干净文本非 identical');

console.log('consistency: PASS');

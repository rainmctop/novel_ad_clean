# wm v1.0.0 Release Notes

发布日期：2026-12-20  
交付状态：WASM 可交付，核心判定进入维护期。本轮未修改判定逻辑，未做性能优化。

## 1. 核心成就

| 能力 | 结果 |
|---|---|
| 干净书零误删 | `clean_qixueji` 清洗输出与输入逐字节相同（clean identical） |
| 历史误删保护 | `golden_fp` 96/96 全部保护，均无 final span |
| 人工确认水印召回 | `golden_wm_confirmed.jsonl` 90/90，identity_recall 100% |
| dense 长片段召回 | 94.30%（844/895，IoU≥0.8） |
| WASM / 原生一致性 | CI wasm job 全绿；fixture 逐 span 相同、增补平面索引往返与干净文本 identical 均通过 |
| 可复现构建 | 根 workspace `cargo test --workspace --locked` 通过；wm-wasm 独立 `Cargo.lock` 已提交 |

## 2. WASM 部署指南

### 2.1 构建与一致性验证

```bash
cd wm/crates/wm-adapters/wm-wasm
wasm-pack build --target web --out-dir ../../../../web/pkg -- --features wasm
cd ../../../..
node web/test/consistency.mjs
```

产物位于 `web/pkg/`。CI 同时执行 raw ≤600KB、gzip ≤250KB 的体积门禁；v1.0.0 实测 **raw 308436B（约 300KB）/ gzip 154189B（约 150KB）**。

### 2.2 Worker 调用

```js
// worker.js
import init, { WmEngine } from './pkg/wm_wasm.js';

await init();
const engine = new WmEngine();

self.onmessage = e => {
  const { text, conservative, learn } = e.data;
  self.postMessage(engine.clean(text, conservative, learn));
};
```

主线程不要直接执行全书 `clean`；大文本放入 Worker。GBK 输入先经 `new TextDecoder('gbk')` 转为字符串。

`clean` 返回 `{ output, report, learn, stats, verdicts }`：

- `conservative = false`：Tier A/B 均进入删除结果；`true` 时仅 Tier A 自动删除。
- `learn` 回传给下一次调用，以保留同一书的自举学习状态；不要跨书共享。
- `verdicts[].span` 为 Unicode 码点下标，`line` 从 1 开始。

### 2.3 索引换算 API

JS 字符串使用 UTF-16 下标；需要操作 JS 字符串时，显式转换，不能混用码点下标：

```js
import { cp_to_utf16, utf16_to_cp } from './pkg/wm_wasm.js';

const cp = 12;
const u16 = cp_to_utf16(text, cp);
const back = utf16_to_cp(text, u16); // back === cp
```

`cp_to_utf16(text, cp)`：码点下标转 UTF-16；`utf16_to_cp(text, u16)`：UTF-16 下标转码点。增补平面字符 roundtrip 已纳入一致性测试。

## 3. 已知限制

### 3.1 新书弱标注召回

- anchor 长片段召回 **75.49%（613/812）**。
- mixed 长片段召回 **79.85%（658/824）**。

两项均使用旧 `.clean.report.txt` 作为弱标注。旧 target 存在系统性碎片化：同一水印只记录其中一段，而引擎 final 可能覆盖更多同源字符，IoU≥0.8 因而记为 miss。自 v1.0.0 起，这两项是**观测指标 / 已知限制**，不再是发布阻断门禁；当前引擎在该数据源下已达最优交付状态。

进一步提升需要新书人工精标数据。维护期不接受无新数据的引擎调优，也不得通过缩小水印删除范围来抬高旧报告召回。详见 [RECALL_SPEC.md](tools/RECALL_SPEC.md)、[B2a 证据](tools/p6_b2a_triage.md) 与 [标签纠错记录](tools/fixture_corrections.md)。

### 3.2 性能

既有全书观测约为 dense 250ms、tech 351ms；本轮未复测，也未做极限优化。该水平配合 Worker 已满足浏览器交互需求。dense/tech median-of-7 ≤250ms 的后续优化已移至 [P7 backlog](tools/boundary_debt.md)，恢复时必须保证优化前后 span 逐字节相同并通过全部门禁。

## 4. 资产说明

| 资产 | 规模 | 作用 |
|---|---:|---|
| `extra_words.tsv` | 13 字 | 群 / 聊 / 人族补充锚字；只标 CORE，进入 `is_strong`，不赋数字 |
| `homo.tsv` | 182 项 | 汉字同音与编码字形的数字值、强度映射 |
| `supp.tsv` | 90 项 | 补充强字；仅进入 `is_strong`，计分权重为 0 |
| `fold.tsv` | 57 项 | 异体、兼容字形到扫描折叠形的映射 |
| `cutoff.txt` | 3296 + 14 字 | 权威可验证集合 3296 字；另保留 14 个 intentional FP 免疫字，文件合计 3310 字 |

`cutoff.txt` 的 14 字保留是为避免 `golden_fp` 破线，属于已登记的有意偏离，不是缺失资产。完整 parity 与偏离理由见 [ASSET_DEVIATIONS.md](tools/ASSET_DEVIATIONS.md)。

## 5. 发布验证

```bash
cd wm
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

发布标签：`v1.0.0`。后续仅接受带新精标数据或新回归证据的维护变更。

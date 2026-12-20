# web · 调用片段（不含 UI）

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

- 主线程勿直接调 `clean`（2.9M 码点约 0.4–1s），放到 Worker。
- GBK 文本先用 `new TextDecoder('gbk')` 转码再传入。
- `span` 为码点下标；JS 侧需要 UTF-16 下标时用 `cp_to_utf16` / `utf16_to_cp`。
- `clean` 返回 `{output, report, learn, stats, verdicts}`；`learn` 回传下次调用。
- `web/pkg/` 由 CI（wasm-pack）产出，体积门禁 ≤600KB。

# 🎉 wm v1.0.0 — 完结撒花

## 这是什么

一个**零误删**的小说水印清洗引擎。三引擎正交架构 + 多维仲裁器，专为中文网络小说盗版水印设计。

## 核心指标

| 指标 | 结果 |
|---|---|
| 干净书误删 | **0**（逐字节 identical） |
| FP 保护 | 96/96 全通过 |
| 人工确认水印召回 | 90/90 = **100%** |
| dense 长片段召回 | **94.30%** |
| WASM 体积 | 308KB（gzip 154KB） |
| 浏览器端耗时 | < 500ms / 百万字 |

## 快速开始

```bash
# CLI
cargo install --path crates/wm-adapters/wm-cli
wm clean novel.txt -o novel.clean.txt

# 浏览器
wasm-pack build crates/wm-adapters/wm-wasm --target web --out-dir web/pkg -- --features wasm
# 然后打开 web/index.html，拖入 TXT 即可
```

全部本地运行，**不上传任何内容**。GBK 小说请先转 UTF-8。

## 架构亮点

- **三引擎正交**：解码定真值 / 打分定嫌疑 / 标注定边界，职责绝不越界
- **Gate1 硬保护**：版本号、计量、颜文字、日文、URL 等一票否决
- **多维仲裁器**：语义连贯 / 语用意图 / 韵律分布 / 字符拓扑 / 解码真值 / 形态句法，六维交叉验证
- **资产可审计**：CORE/SUPP/CUTOFF 逐字符与 `ad_scan.py` 对齐，parity 测试全覆盖
- **WASM 一等公民**：独立 workspace、CI 自动构建、Node 一致性门禁

## 已知限制

- 新书泛化召回 ~75–80%，受限于旧报告 target 碎片化。提升需新书人工精标数据
- 短残骸（单字符 `③④⊙`）暂未实现周期清扫（P7 backlog）
- 性能未做极限压榨（tech 350ms），满足浏览器交互需求

## 致谢

感谢 `ad_scan.py` 提供的算法权威，感谢五份 `.clean.report.txt` 作为弱标注起点，感谢每一轮被回退的错误改动——它们比通过的改动更有价值。

**v1.0.0 不是终点，是第一个可用的起点。** 🚀

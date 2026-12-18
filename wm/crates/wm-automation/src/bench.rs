//! Bench：criterion 风格基准，输出 ns/char、分配次数、峰值内存。
//! P0 仅定义结果结构；实现于 P6。

/// 基准结果。
#[derive(Clone, Debug, Default)]
pub struct BenchReport {
    /// 每字符纳秒。
    pub ns_per_char: f64,
    /// 分配次数（经全局分配器计数器）。
    pub allocs: u64,
    /// 峰值内存（字节）。
    pub peak_bytes: u64,
    /// 总用时（微秒）。
    pub elapsed_us: u64,
}

/// 运行基准（骨架）。
pub fn run(_corpus: &std::path::Path) -> wm_core::Result<BenchReport> {
    todo!("P6: 目标 native ≤100ms / WASM ≤150ms / 峰值内存 ≤3×")
}

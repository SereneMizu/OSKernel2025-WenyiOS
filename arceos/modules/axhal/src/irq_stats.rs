
use alloc::collections::BTreeMap;
use spin::RwLock;

/// 中断统计
static IRQ_STATS: RwLock<BTreeMap<usize, u64>> = RwLock::new(BTreeMap::new());

pub fn increment_irq_count(irq_num: usize) {
    let mut stats = IRQ_STATS.write();
    *stats.entry(irq_num).or_insert(0) += 1;
}

pub fn get_irq_count(irq_num: usize) -> u64 {
    IRQ_STATS.read().get(&irq_num).copied().unwrap_or(0)
}

pub fn get_all_irq_stats() -> alloc::vec::Vec<(usize, u64)> {
    let stats = IRQ_STATS.read();
    stats.iter().map(|(&irq, &count)| (irq, count)).collect()
}

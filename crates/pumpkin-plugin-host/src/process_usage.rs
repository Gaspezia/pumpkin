//! Resource usage of the server process, read from the OS and its cgroup.

/// CPU time (ms) and resident set size (bytes) of the server process.
pub fn current_process_usage() -> Option<(u64, u64)> {
    let pid = sysinfo::get_current_pid().ok()?;
    let mut sys = sysinfo::System::new().ok()?;
    sys.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::Some(&[pid]),
        false,
        sysinfo::ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory(),
    );
    let process = sys.process(pid)?;
    Some((process.accumulated_cpu_time(), process.memory()))
}

/// CPUs the process may use: cgroup v2 `cpu.max`, else cgroup v1 `cpu.cfs_quota_us` / `cpu.cfs_period_us`
/// (quota rounded up), else the number of logical CPUs.
pub fn available_cpus() -> u32 {
    let read = |path: &str| std::fs::read_to_string(path).ok();
    read("/sys/fs/cgroup/cpu.max")
        .and_then(|max| parse_cpu_max(&max))
        .or_else(|| {
            let quota = read("/sys/fs/cgroup/cpu/cpu.cfs_quota_us")?;
            let period = read("/sys/fs/cgroup/cpu/cpu.cfs_period_us")?;
            cpu_quota(quota.trim().parse().ok()?, period.trim().parse().ok()?)
        })
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map_or(1, |n| u32::try_from(n.get()).unwrap_or(u32::MAX))
        })
}

/// cgroup v2 `cpu.max` (`"<quota> <period>"` or `"max <period>"`).
fn parse_cpu_max(content: &str) -> Option<u32> {
    let mut parts = content.split_whitespace();
    let quota = parts.next()?.parse().ok()?;
    let period = parts.next()?.parse().ok()?;
    cpu_quota(quota, period)
}

/// `ceil(quota / period)`, `None` without a positive quota (no limit).
fn cpu_quota(quota: i64, period: i64) -> Option<u32> {
    let quota = u64::try_from(quota).ok().filter(|&q| q > 0)?;
    let period = u64::try_from(period).ok().filter(|&p| p > 0)?;
    u32::try_from(quota.div_ceil(period)).ok()
}

/// Memory limit of the cgroup: v2 `memory.max`, else v1 `memory.limit_in_bytes`.
pub fn cgroup_memory_limit() -> Option<u64> {
    let read = |path: &str| std::fs::read_to_string(path).ok();
    read("/sys/fs/cgroup/memory.max").map_or_else(
        || {
            read("/sys/fs/cgroup/memory/memory.limit_in_bytes")
                .and_then(|v1| parse_memory_limit(&v1))
        },
        |v2| parse_memory_limit(&v2),
    )
}

/// Working set of the cgroup: v2 `memory.current` - `inactive_file` (`memory.stat`), else
/// v1 `memory.usage_in_bytes` - `total_inactive_file`. `None` outside a cgroup.
pub fn cgroup_working_set() -> Option<u64> {
    let read = |path: &str| std::fs::read_to_string(path).ok();
    if let Some(usage) = read("/sys/fs/cgroup/memory.current") {
        return working_set(
            &usage,
            &read("/sys/fs/cgroup/memory.stat")?,
            "inactive_file",
        );
    }
    working_set(
        &read("/sys/fs/cgroup/memory/memory.usage_in_bytes")?,
        &read("/sys/fs/cgroup/memory/memory.stat")?,
        "total_inactive_file",
    )
}

/// `usage` minus the `inactive_key` line of a `memory.stat` (saturating at 0).
fn working_set(usage: &str, stat: &str, inactive_key: &str) -> Option<u64> {
    let usage = usage.trim().parse::<u64>().ok()?;
    let inactive = stat.lines().find_map(|line| {
        let (key, value) = line.split_once(' ')?;
        (key == inactive_key).then(|| value.trim().parse::<u64>().ok())?
    })?;
    Some(usage.saturating_sub(inactive))
}

/// A byte count; `max` (v2) and the huge "unlimited" value of v1 (about 2^63) mean no limit.
fn parse_memory_limit(content: &str) -> Option<u64> {
    content
        .trim()
        .parse::<u64>()
        .ok()
        .filter(|&bytes| bytes < 1 << 60)
}

#[cfg(test)]
mod tests {
    use super::{cpu_quota, parse_cpu_max, parse_memory_limit, working_set};

    #[test]
    fn cgroup_cpu_quota_is_rounded_up() {
        assert_eq!(parse_cpu_max("200000 100000\n"), Some(2));
        assert_eq!(parse_cpu_max("150000 100000"), Some(2));
        assert_eq!(parse_cpu_max("50000 100000"), Some(1));
        assert_eq!(parse_cpu_max("max 100000"), None);
        assert_eq!(parse_cpu_max(""), None);
        assert_eq!(cpu_quota(-1, 100_000), None);
    }

    #[test]
    fn cgroup_memory_limit_ignores_unlimited() {
        assert_eq!(parse_memory_limit("1073741824\n"), Some(1_073_741_824));
        assert_eq!(parse_memory_limit("max\n"), None);
        assert_eq!(parse_memory_limit("9223372036854771712"), None);
    }

    #[test]
    fn working_set_subtracts_inactive_file() {
        let v2 = "anon 100\nfile 900\ninactive_anon 5\ninactive_file 300\nactive_file 600\n";
        assert_eq!(working_set("1000\n", v2, "inactive_file"), Some(700));
        // `total_inactive_file` (v1) must not match the v2 key and vice versa.
        let v1 = "cache 900\ninactive_file 1\ntotal_inactive_file 250\n";
        assert_eq!(working_set("1000", v1, "total_inactive_file"), Some(750));
        assert_eq!(working_set("100", v2, "inactive_file"), Some(0));
        assert_eq!(working_set("1000", "anon 1\n", "inactive_file"), None);
        assert_eq!(working_set("max", v2, "inactive_file"), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn current_process_usage_is_read() {
        assert!(super::current_process_usage().is_some_and(|(_cpu_ms, rss)| rss > 0));
    }
}

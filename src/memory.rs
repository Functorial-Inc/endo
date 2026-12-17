// @arch module local: Read how much memory is free, and how much a program holds
//! Lean maps Mathlib's files into memory: over 5 GB that the system can drop and read again.
//! Only private memory counts here, or every Mathlib check would look too large.

const MIB: u64 = 1024 * 1024;

// @arch node: Private memory of every process in a group, in MiB
/// `None` where it cannot be read.
pub fn held(group: u32) -> Option<u64> {
    platform::held(group).map(|b| b / MIB)
}

// @arch node: Memory a new program could take, in MiB, within this container's limit
pub fn available() -> Option<u64> {
    platform::available().map(|b| b / MIB)
}

#[cfg(target_os = "macos")]
mod platform {
    pub fn held(group: u32) -> Option<u64> {
        let mut pids = [0 as libc::pid_t; 256];
        // SAFETY: the buffer and its size in bytes belong together.
        let n = unsafe {
            libc::proc_listpgrppids(
                group as libc::pid_t,
                pids.as_mut_ptr().cast(),
                std::mem::size_of_val(&pids) as libc::c_int,
            )
        };
        let mut total = None;
        for &pid in pids.iter().take(usize::try_from(n).ok()?) {
            if pid == 0 {
                continue;
            }
            // SAFETY: all zeros is a valid rusage_info_v4, and the flavor names that type.
            let (ok, info) = unsafe {
                let mut info: libc::rusage_info_v4 = std::mem::zeroed();
                let ok = libc::proc_pid_rusage(
                    pid,
                    libc::RUSAGE_INFO_V4,
                    (&mut info as *mut libc::rusage_info_v4).cast(),
                );
                (ok == 0, info)
            };
            if ok {
                *total.get_or_insert(0) += info.ri_phys_footprint;
            }
        }
        total
    }

    pub fn available() -> Option<u64> {
        let out = std::process::Command::new("/usr/bin/vm_stat")
            .output()
            .ok()?;
        super::vm_stat(&String::from_utf8_lossy(&out.stdout))
    }
}

/// Free pages and those the system gives up without writing anything.
#[cfg(any(target_os = "macos", test))]
fn vm_stat(text: &str) -> Option<u64> {
    let page: u64 = text
        .lines()
        .next()?
        .split("page size of ")
        .nth(1)?
        .split(' ')
        .next()?
        .parse()
        .ok()?;
    let pages = |name: &str| -> Option<u64> {
        let line = text.lines().find_map(|l| l.strip_prefix(name))?;
        line.trim().trim_end_matches('.').parse().ok()
    };
    let free = pages("Pages free:")? + pages("Pages speculative:")? + pages("Pages inactive:")?;
    Some(free * page)
}

#[cfg(target_os = "linux")]
mod platform {
    use std::fs::read_to_string;
    use std::path::Path;

    pub fn held(group: u32) -> Option<u64> {
        let mut total = None;
        for entry in std::fs::read_dir("/proc").ok()?.flatten() {
            let dir = entry.path();
            let Ok(stat) = read_to_string(dir.join("stat")) else {
                continue;
            };
            if super::process_group(&stat) != Some(group) {
                continue;
            }
            if let Some(b) = read_to_string(dir.join("status"))
                .ok()
                .and_then(|s| super::kilobytes(&s, "RssAnon:"))
            {
                *total.get_or_insert(0) += b;
            }
        }
        total
    }

    pub fn available() -> Option<u64> {
        let host = super::kilobytes(&read_to_string("/proc/meminfo").ok()?, "MemAvailable:")?;
        Some(container().map_or(host, |c| c.min(host)))
    }

    /// What is left under the tightest memory limit of this cgroup and the ones above it.
    fn container() -> Option<u64> {
        let groups = read_to_string("/proc/self/cgroup").ok()?;
        let own = groups.lines().find_map(|l| l.strip_prefix("0::/"))?;
        let root = Path::new("/sys/fs/cgroup");
        let dir = root.join(own);
        dir.ancestors()
            .take_while(|d| d.starts_with(root))
            .filter_map(|d| {
                let read = |name| read_to_string(d.join(name)).ok();
                let max: u64 = read("memory.max")?.trim().parse().ok()?;
                let used: u64 = read("memory.current")?.trim().parse().ok()?;
                let cache = read("memory.stat")
                    .and_then(|s| {
                        s.lines()
                            .find_map(|l| l.strip_prefix("inactive_file "))?
                            .parse::<u64>()
                            .ok()
                    })
                    .unwrap_or(0);
                Some(max.saturating_sub(used.saturating_sub(cache)))
            })
            .min()
    }
}

/// The group in /proc/PID/stat. The name before it is in parentheses and may hold anything.
#[cfg(any(target_os = "linux", test))]
fn process_group(stat: &str) -> Option<u32> {
    let (_, rest) = stat.rsplit_once(')')?;
    rest.split_whitespace().nth(2)?.parse().ok()
}

#[cfg(any(target_os = "linux", test))]
fn kilobytes(text: &str, name: &str) -> Option<u64> {
    let line = text.lines().find_map(|l| l.strip_prefix(name))?;
    let n: u64 = line.split_whitespace().next()?.parse().ok()?;
    Some(n * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_the_formats_of_both_systems() {
        let stat = "42 (a) b (c) S 7 99 99 0 -1";
        assert_eq!(process_group(stat), Some(99));
        assert_eq!(
            kilobytes("Name: x\nRssAnon:\t   2048 kB\n", "RssAnon:"),
            Some(2048 * 1024)
        );
        let text = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\n\
            Pages free:          10.\nPages active:   9.\nPages inactive:   20.\nPages speculative:  30.\n";
        assert_eq!(vm_stat(text), Some(60 * 16384));
        assert_eq!(vm_stat("nothing"), None);
    }

    #[test]
    fn this_machine_can_be_measured() {
        assert!(available().unwrap() > 0);
        // SAFETY: getpgrp takes no arguments and always succeeds.
        assert!(held(unsafe { libc::getpgrp() } as u32).is_some());
    }
}

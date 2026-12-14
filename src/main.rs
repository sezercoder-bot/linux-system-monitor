use std::{env, fs, io, process::Command, thread, time::Duration};

fn cpu_ticks() -> io::Result<(u64, u64)> {
    let data = fs::read_to_string("/proc/stat")?;
    let ticks: Vec<u64> = data
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(str::parse)
        .collect::<Result<_, _>>()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Invalid CPU counters"))?;
    if ticks.len() < 5 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Missing CPU counters",
        ));
    }
    Ok((ticks.iter().sum(), ticks[3] + ticks[4]))
}

fn memory(data: &str, key: &str) -> io::Result<u64> {
    data.lines()
        .find_map(|line| line.strip_prefix(key))
        .and_then(|tail| tail.split_whitespace().next()?.parse().ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, key.to_string()))
}

fn cpu_percent(previous: (u64, u64), current: (u64, u64)) -> Option<f64> {
    let total = current.0.checked_sub(previous.0)?;
    let idle = current.1.checked_sub(previous.1)?;
    if total == 0 || idle > total {
        return None;
    }
    Some(100.0 * (total - idle) as f64 / total as f64)
}
fn display(previous: (u64, u64), current: (u64, u64), json: bool) -> io::Result<()> {
    let usage = cpu_percent(previous, current);
    let mem = fs::read_to_string("/proc/meminfo")?;
    let capacity = memory(&mem, "MemTotal:")?;
    let used = capacity.saturating_sub(memory(&mem, "MemAvailable:")?);
    if json {
        let cpu = usage
            .map(|n| format!("{n:.2}"))
            .unwrap_or_else(|| "null".into());
        println!(r#"{{"cpu_percent":{cpu},"used_kib":{used},"total_kib":{capacity}}}"#);
        return Ok(());
    }
    let usage = usage
        .map(|n| format!("{n:.1}%"))
        .unwrap_or_else(|| "n/a".into());
    println!(
        "CPU {usage}   RAM {} / {} MiB",
        used / 1024,
        capacity / 1024
    );
    for (name, args, fallback) in [
        ("df", vec!["-h", "/"], "Disk data unavailable"),
        (
            "nvidia-smi",
            vec![
                "--query-gpu=name,utilization.gpu,memory.used",
                "--format=csv",
            ],
            "NVIDIA metrics unavailable",
        ),
        (
            "ps",
            vec!["-eo", "pid,comm,rss", "--sort=-rss"],
            "Process data unavailable",
        ),
    ] {
        match Command::new(name).args(args).output() {
            Ok(result) if result.status.success() => {
                let limit = if name == "ps" { 6 } else { usize::MAX };
                for line in String::from_utf8_lossy(&result.stdout).lines().take(limit) {
                    println!("{line}");
                }
            }
            _ => println!("{fallback}"),
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let invalid = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Use --watch or --json [1..3600]",
        )
    };
    let (watch, json, count) = match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => (false, false, 1),
        [flag] if flag == "--watch" => (true, false, 1),
        [flag] if flag == "--json" => (false, true, 1),
        [flag, n] if flag == "--json" => (
            false,
            true,
            n.parse::<u32>()
                .ok()
                .filter(|v| (1..=3600).contains(v))
                .ok_or_else(invalid)?,
        ),
        _ => return Err(invalid()),
    };
    let mut previous = cpu_ticks()?;
    let mut remaining = count;
    loop {
        thread::sleep(Duration::from_secs(1));
        let current = cpu_ticks()?;
        if watch {
            print!("\x1b[2J\x1b[H");
        }
        display(previous, current, json)?;
        previous = current;
        if !watch {
            remaining -= 1;
            if remaining == 0 {
                break;
            }
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn valid_cpu() {
        assert_eq!(cpu_percent((10, 5), (110, 80)), Some(25.0))
    }
    #[test]
    fn bad_cpu() {
        assert_eq!(cpu_percent((1, 1), (1, 1)), None);
        assert_eq!(cpu_percent((20, 10), (2, 1)), None);
        assert_eq!(cpu_percent((0, 0), (10, 11)), None);
    }
    #[test]
    fn mem_keys() {
        assert_eq!(
            memory("MemFree: 2 kB\nMemAvailable: 54 kB", "MemAvailable:").unwrap(),
            54
        );
    }
}

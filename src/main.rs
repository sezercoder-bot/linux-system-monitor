use std::{env, fs, io, thread, time::Duration, process::Command};

fn cpu_ticks() -> io::Result<(u64, u64)> {
    let data = fs::read_to_string("/proc/stat")?;
    let ticks: Vec<u64> = data.lines().next().unwrap_or_default()
        .split_whitespace().skip(1).take(8)
        .map(str::parse).collect::<Result<_, _>>()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Invalid CPU counters"))?;
    if ticks.len() < 5 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Missing CPU counters"));
    }
    Ok((ticks.iter().sum(), ticks[3] + ticks[4]))
}

fn memory(data: &str, key: &str) -> io::Result<u64> {
    data.lines().find_map(|line| line.strip_prefix(key))
        .and_then(|tail| tail.split_whitespace().next()?.parse().ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, key.to_string()))
}

fn display(previous: (u64, u64), current: (u64, u64)) -> io::Result<()> {
    let total = current.0.saturating_sub(previous.0).max(1);
    let idle = current.1.saturating_sub(previous.1);
    let usage = 100.0 * total.saturating_sub(idle) as f64 / total as f64;
    let mem = fs::read_to_string("/proc/meminfo")?;
    let capacity = memory(&mem, "MemTotal:")?;
    let used = capacity.saturating_sub(memory(&mem, "MemAvailable:")?);
    println!("CPU {usage:.1}%   RAM {} / {} MiB", used / 1024, capacity / 1024);
    for (name, args, fallback) in [
        ("df", vec!["-h", "/"], "Disk data unavailable"),
        ("nvidia-smi", vec!["--query-gpu=name,utilization.gpu,memory.used", "--format=csv"], "NVIDIA metrics unavailable"),
        ("ps", vec!["-eo", "pid,comm,rss", "--sort=-rss"], "Process data unavailable"),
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
    let watch = match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => false,
        [flag] if flag == "--watch" => true,
        _ => return Err(io::Error::new(io::ErrorKind::InvalidInput, "Use --watch or no arguments")),
    };
    let mut previous = cpu_ticks()?;
    loop {
        thread::sleep(Duration::from_secs(1));
        let current = cpu_ticks()?;
        if watch { print!("\x1b[2J\x1b[H"); }
        display(previous, current)?;
        if !watch { break; }
        previous = current;
    }
    Ok(())
}

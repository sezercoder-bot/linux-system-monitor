use std::{env, fs, io, process::Command, thread, time::Duration};

fn parse_cpu_ticks(data: &str) -> io::Result<(u64, u64)> {
    let mut fields = data.lines().next().unwrap_or_default().split_whitespace();
    if fields.next() != Some("cpu") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Missing CPU label",
        ));
    }
    let ticks: Vec<u64> = fields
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

fn cpu_ticks() -> io::Result<(u64, u64)> {
    let data = fs::read_to_string("/proc/stat")?;
    parse_cpu_ticks(&data)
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

fn format_json_sample(usage: Option<f64>, used: u64, capacity: u64) -> String {
    let cpu = usage
        .map(|n| format!("{n:.2}"))
        .unwrap_or_else(|| "null".into());
    format!(r#"{{"cpu_percent":{cpu},"used_kib":{used},"total_kib":{capacity}}}"#)
}

fn display(previous: (u64, u64), current: (u64, u64), json: bool) -> io::Result<()> {
    let usage = cpu_percent(previous, current);
    let mem = fs::read_to_string("/proc/meminfo")?;
    let capacity = memory(&mem, "MemTotal:")?;
    let used = capacity.saturating_sub(memory(&mem, "MemAvailable:")?);
    if json {
        println!("{}", format_json_sample(usage, used, capacity));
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
    let commands: [(&str, &[&str], &str); 3] = [
        ("df", &["-h", "/"], "Disk data unavailable"),
        (
            "nvidia-smi",
            &[
                "--query-gpu=name,utilization.gpu,memory.used",
                "--format=csv",
            ],
            "NVIDIA metrics unavailable",
        ),
        (
            "ps",
            &["-eo", "pid,comm,rss", "--sort=-rss"],
            "Process data unavailable",
        ),
    ];
    for (name, args, fallback) in commands {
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

fn parse_args<I, S>(args: I) -> io::Result<(bool, bool, u32)>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let invalid = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Use --watch or --json [1..3600]",
        )
    };
    let collected: Vec<String> = args.into_iter().map(|s| s.as_ref().to_string()).collect();
    let refs: Vec<&str> = collected.iter().map(String::as_str).collect();
    match refs.as_slice() {
        [] => Ok((false, false, 1)),
        ["--watch"] => Ok((true, false, 1)),
        ["--json"] => Ok((false, true, 1)),
        ["--json", n] => Ok((
            false,
            true,
            n.parse::<u32>()
                .ok()
                .filter(|v| (1..=3600).contains(v))
                .ok_or_else(invalid)?,
        )),
        _ => Err(invalid()),
    }
}

fn main() -> io::Result<()> {
    let (watch, json, count) = parse_args(env::args().skip(1))?;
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
        assert_eq!(cpu_percent((10, 5), (110, 80)), Some(25.0));
        assert_eq!(cpu_percent((10, 5), (110, 5)), Some(100.0));
        assert_eq!(cpu_percent((10, 5), (110, 105)), Some(0.0));
    }

    #[test]
    fn bad_cpu() {
        assert_eq!(cpu_percent((1, 1), (1, 1)), None);
        assert_eq!(cpu_percent((20, 10), (2, 1)), None);
        assert_eq!(cpu_percent((10, 10), (20, 5)), None);
        assert_eq!(cpu_percent((0, 0), (10, 11)), None);
    }

    #[test]
    fn parse_proc_stat_valid_and_invalid() {
        assert_eq!(
            parse_cpu_ticks("cpu  10 2 8 60 20 0 0 0 99 99\ncpu0 1 2 3 4 5\n").unwrap(),
            (100, 80)
        );
        assert_eq!(parse_cpu_ticks("cpu 1 2 3 4 5").unwrap(), (15, 9));
        for bad in [
            "",
            "cpu0 1 2 3 4 5",
            "cpu 1 2 3 4",
            "cpu 1 2 x 4 5",
        ] {
            assert_eq!(
                parse_cpu_ticks(bad).unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
        }
    }

    #[test]
    fn mem_keys() {
        assert_eq!(
            memory("MemFree: 2 kB\nMemAvailable: 54 kB", "MemAvailable:").unwrap(),
            54
        );
        assert_eq!(
            memory("MemTotal: 100 kB", "MemAvailable:")
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(
            memory("MemTotal: nope kB", "MemTotal:")
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn cli_args() {
        assert_eq!(parse_args::<[&str; 0], &str>([]).unwrap(), (false, false, 1));
        assert_eq!(parse_args(["--watch"]).unwrap(), (true, false, 1));
        assert_eq!(parse_args(["--json"]).unwrap(), (false, true, 1));
        assert_eq!(parse_args(["--json", "1"]).unwrap(), (false, true, 1));
        assert_eq!(parse_args(["--json", "3600"]).unwrap(), (false, true, 3600));
        for bad in [
            ["--unknown"].as_slice(),
            ["--watch", "--json"].as_slice(),
            ["--json", "0"].as_slice(),
            ["--json", "3601"].as_slice(),
            ["--json", "-1"].as_slice(),
            ["--json", "abc"].as_slice(),
            ["--json", "1", "extra"].as_slice(),
        ] {
            assert_eq!(
                parse_args(bad.iter().copied()).unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
        }
    }

    #[test]
    fn json_sample_formatting() {
        assert_eq!(
            format_json_sample(Some(12.345), 256, 1024),
            r#"{"cpu_percent":12.35,"used_kib":256,"total_kib":1024}"#
        );
        assert_eq!(
            format_json_sample(None, 0, 1024),
            r#"{"cpu_percent":null,"used_kib":0,"total_kib":1024}"#
        );
    }
}

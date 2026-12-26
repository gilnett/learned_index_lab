// Copyright (c) Learned Index
// Comparative table rendering and Markdown reporting

use crate::bench::target::TargetAggregateSummary;

pub fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

/// Formats a memory size stored in KiB as a uniform MiB string (3 decimal places).
#[inline]
pub fn format_mib(memory_kib: f64) -> String {
    format!("{:.3}", memory_kib / 1024.0)
}

/// Computes the speed ratio `baseline_latency_ns / target_latency_ns`.
/// Returns `1.0` when `target_latency_ns <= 0.0` or non-finite.
#[inline]
pub fn relative_speed(baseline_latency_ns: f64, target_latency_ns: f64) -> f64 {
    if target_latency_ns > 0.0 && baseline_latency_ns.is_finite() && target_latency_ns.is_finite() {
        baseline_latency_ns / target_latency_ns
    } else {
        1.0
    }
}

/// Renders the comparative matrix table and a clean, unit-consistent Markdown summary.
pub fn print_comparative_table(title: &str, summaries: &[TargetAggregateSummary]) {
    if summaries.is_empty() {
        return;
    }

    println!("\n{}", "=".repeat(110));
    println!("   {}", title);
    println!("{}", "=".repeat(110));

    // 1. Column-oriented display
    let col_w = 18;
    print!("{:<30}", "| Metric / Target");
    for s in summaries {
        print!("| {:^width$} ", s.label, width = col_w);
    }
    println!("|");

    print!("{:<30}", "|:----------------------------");
    for _ in summaries {
        print!("|:{:-<width$}:", "", width = col_w);
    }
    println!("|");

    // Build Time (ms)
    print!("{:<30}", "| Build Time (ms)");
    for s in summaries {
        print!("| {:>width$.2} ", s.mean_build_ms, width = col_w);
    }
    println!("|");

    // Hit Latency (ns)
    print!("{:<30}", "| Hit Latency (ns)");
    for s in summaries {
        print!("| {:>width$.1} ", s.mean_hit_ns, width = col_w);
    }
    println!("|");

    // Miss Latency (ns)
    print!("{:<30}", "| Miss Latency (ns)");
    for s in summaries {
        print!("| {:>width$.1} ", s.mean_miss_ns, width = col_w);
    }
    println!("|");

    // Lower Bound Latency (ns)
    print!("{:<30}", "| Lower Bound (ns)");
    for s in summaries {
        print!("| {:>width$.1} ", s.mean_lb_ns, width = col_w);
    }
    println!("|");

    // Index Metadata (MiB)
    print!("{:<30}", "| Index Metadata (MiB)");
    for s in summaries {
        let mem_str = format_mib(s.mean_memory_kb);
        print!("| {:>width$} ", mem_str, width = col_w);
    }
    println!("|");

    // Segment Count (if any segmented target is present)
    if summaries.iter().any(|s| s.mean_segments > 0) {
        print!("{:<30}", "| Segment Count");
        for s in summaries {
            let seg_str = if s.mean_segments > 0 {
                s.mean_segments.to_string()
            } else {
                "N/A".to_string()
            };
            print!("| {:>width$} ", seg_str, width = col_w);
        }
        println!("|");
    }

    // Divider
    print!("{:<30}", "|=============================");
    for _ in summaries {
        print!("|={:=<width$}=", "", width = col_w);
    }
    println!("|");

    // Mean Total Latency (ns)
    print!("{:<30}", "| Mean Total Latency (ns)");
    for s in summaries {
        print!("| {:>width$.1} ", s.mean_total_latency_ns, width = col_w);
    }
    println!("|");

    // Speed Ratio vs Baseline (computed on Mean Total Latency)
    let baseline_total = summaries[0].mean_total_latency_ns;
    if summaries.len() > 1 {
        print!("{:<30}", format!("| Speed Ratio vs {}", summaries[0].label));
        for s in summaries {
            let sp = relative_speed(baseline_total, s.mean_total_latency_ns);
            print!("| {:>width$.2}x ", sp, width = col_w - 1);
        }
        println!("|");
    }
    println!("{}\n", "-".repeat(110));

    // 2. Row-oriented Markdown table (pure numeric cells, uniform units per column)
    println!("Markdown Summary:");
    println!(
        "| Target | Build Time (ms) | Hit Latency (ns) | Miss Latency (ns) | Lower Bound (ns) | Index Metadata (MiB) | Mean Total Latency (ns) | Speed Ratio vs {} |",
        summaries[0].label
    );
    println!("| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
    for s in summaries {
        let mem_str = format_mib(s.mean_memory_kb);
        let sp = relative_speed(baseline_total, s.mean_total_latency_ns);
        println!(
            "| {:<14} | {:>15.2} | {:>16.1} | {:>17.1} | {:>16.1} | {:>20} | {:>23.1} | {:>19.2}x |",
            s.label,
            s.mean_build_ms,
            s.mean_hit_ns,
            s.mean_miss_ns,
            s.mean_lb_ns,
            mem_str,
            s.mean_total_latency_ns,
            sp
        );
    }
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mean_empty_and_values() {
        assert_eq!(mean(&[]), 0.0);
        assert!((mean(&[10.0, 20.0, 30.0]) - 20.0).abs() < 1e-12);
    }

    #[test]
    fn test_format_mib_uniform_precision() {
        assert_eq!(format_mib(0.0), "0.000");
        assert_eq!(format_mib(1024.0), "1.000");
        assert_eq!(format_mib(3.1), "0.003");
    }

    #[test]
    fn test_relative_speed_on_total_latency() {
        assert!((relative_speed(200.0, 100.0) - 2.0).abs() < 1e-12);
        assert!((relative_speed(34.9, 100.3) - (34.9 / 100.3)).abs() < 1e-12);
        assert_eq!(relative_speed(100.0, 0.0), 1.0);
    }
}

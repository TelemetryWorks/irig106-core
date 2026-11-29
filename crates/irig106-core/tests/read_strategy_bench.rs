//! Informational actual direct/hybrid and owning protected-reader comparisons.
use irig106_core::*;
use std::{
    io::{self, Read},
    time::{Duration, Instant},
};
#[path = "support/watchdog.rs"]
mod support;
use support::watchdog;

fn frame(p: u32, channel: u16, kind: u8, flags: u8) -> Vec<u8> {
    let mut b = vec![0x5a; p as usize];
    b[..24].fill(0);
    b[..2].copy_from_slice(&[0x25, 0xeb]);
    b[2..4].copy_from_slice(&channel.to_le_bytes());
    b[4..8].copy_from_slice(&p.to_le_bytes());
    b[8..12].copy_from_slice(&4u32.to_le_bytes());
    b[14] = flags;
    b[15] = kind;
    let sum = b[..22].chunks_exact(2).fold(0u16, |s, w| {
        s.wrapping_add(u16::from_le_bytes([w[0], w[1]]))
    });
    b[22..24].copy_from_slice(&sum.to_le_bytes());
    b
}
struct Counted<R> {
    input: R,
    calls: usize,
}
impl<R: Read> Read for Counted<R> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.calls += 1;
        self.input.read(b)
    }
}

#[test]
#[ignore = "owner decision evidence only; release-mode matrix runs explicitly in CI"]
fn small_body_read_strategy_benchmark() {
    watchdog(Duration::from_secs(120), || {
        read_benchmark_case(false, false)
    });
}
#[test]
#[ignore = "checksum cost evidence only; release-mode CI, no timing gate"]
fn data_checksum_cost_benchmark() {
    watchdog(Duration::from_secs(120), || {
        read_benchmark_case(true, false)
    });
}
#[test]
#[ignore = "CI-only protected versus legacy hybrid transport, no timing gate"]
fn protected_reader_cost_benchmark() {
    watchdog(Duration::from_secs(120), || {
        read_benchmark_case(false, true)
    });
}
fn machine_evidence() {
    let model = std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|raw| {
            raw.lines()
                .find_map(|line| {
                    let (key, value) = line.split_once(':')?;
                    matches!(key.trim(), "model name" | "Hardware" | "Processor")
                        .then(|| value.trim().to_owned())
                })
                .or_else(|| {
                    let fields: Vec<_> = raw
                        .lines()
                        .filter(|line| {
                            line.starts_with("CPU implementer") || line.starts_with("CPU part")
                        })
                        .take(2)
                        .collect();
                    (!fields.is_empty()).then(|| fields.join("; "))
                })
        })
        .unwrap_or_else(|| "unavailable (/proc/cpuinfo has no model)".to_owned());
    macro_rules! features {
        ($($feature:literal),* $(,)?) => {
            [$(( $feature, cfg!(target_feature = $feature) )),*]
                .into_iter().filter_map(|(name, enabled)| enabled.then_some(name)).collect::<Vec<_>>()
        };
    }
    // Compile-time ISA flags, not the runtime CPU's potentially wider features.
    let features = features!(
        "fxsr", "sse", "sse2", "sse3", "ssse3", "sse4.1", "sse4.2", "avx", "avx2", "avx512f",
        "avx512bw", "avx512dq", "avx512vl", "fma", "neon", "sve", "sve2"
    );
    println!(
        "benchmark_machine arch={} os={} cpu_model={model}",
        std::env::consts::ARCH,
        std::env::consts::OS
    );
    println!("benchmark_target_features={features:?} (compile-time baseline/vector flags)");
}
fn read_benchmark_case(checksums: bool, protected_comparison: bool) {
    machine_evidence();
    use std::{
        fs::{File, OpenOptions},
        io::{BufWriter, Write},
        time::SystemTime,
    };
    // Exactly one counter read. Linux accounts that read after producing its
    // snapshot; subtract its contribution from the following snapshot delta.
    fn kernel_reads() -> Option<u64> {
        #[cfg(target_os = "linux")]
        {
            let mut raw = [0; 512];
            let n = File::open("/proc/thread-self/io")
                .ok()?
                .read(&mut raw)
                .ok()?;
            std::str::from_utf8(&raw[..n])
                .ok()?
                .lines()
                .find_map(|line| line.strip_prefix("syscr: "))?
                .trim()
                .parse()
                .ok()
        }
        #[cfg(not(target_os = "linux"))]
        {
            None
        }
    }
    struct Temp(std::path::PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    struct Sample {
        seconds: f64,
        calls: usize,
        kernel: Option<u64>,
    }
    fn measure<R: Read>(
        input: R,
        count: impl FnOnce(R) -> usize,
        pool: &BlockPool,
        buf: &mut PacketBuf,
        packets: usize,
        policy: WholePolicy,
        mode: (Option<bool>, bool),
    ) -> Sample {
        let (expected_checksum, protected) = mode;
        enum Reader<R> {
            Legacy(WholePacketReader<R>),
            Protected(ProtectedReader<R>),
        }
        let mut reader = if protected {
            Reader::Protected(
                ProtectedReader::stream(input, policy, pool.clone(), ReserveLimits::default())
                    .unwrap(),
            )
        } else {
            Reader::Legacy(WholePacketReader::stream(input, policy, pool.clone()).unwrap())
        };
        let deadline = Instant::now() + Duration::from_secs(60);
        let before = kernel_reads();
        let start = Instant::now();
        let mut seen = 0usize;
        let mut digest = 0usize;
        let mut checksum_outcomes = 0u8;
        while let Some(event) = match &mut reader {
            Reader::Legacy(r) => r.next_packet_into(buf, deadline),
            Reader::Protected(r) => r.next_packet(deadline),
        }
        .unwrap()
        {
            assert!(matches!(event, WholeEvent::Packet));
            let packet = match &reader {
                Reader::Legacy(_) => &*buf,
                Reader::Protected(r) => r.packet().unwrap(),
            };
            let bytes = std::hint::black_box(packet.contiguous().unwrap());
            digest = digest.wrapping_add(usize::from(bytes[0]));
            // Retain a fixed outcome mask; assert after timing. Every measured
            // packet must have exactly the requested state, with no extra pass
            // or per-packet history allocation.
            checksum_outcomes |=
                match std::hint::black_box(packet.info().unwrap().ranges.data_checksum) {
                    DataChecksumState::Absent => 1,
                    DataChecksumState::NotChecked => 2,
                    DataChecksumState::Verified { .. } => 4,
                    _ => 8,
                };
            seen += 1;
        }
        let seconds = start.elapsed().as_secs_f64();
        let after = kernel_reads();
        let kernel = before.zip(after).map(|(a, b)| b - a - 1);
        assert_eq!(
            checksum_outcomes,
            match expected_checksum {
                Some(true) => 4,  // Every ON packet Verified; no other outcome bit.
                Some(false) => 2, // Every OFF packet NotChecked.
                None => 1,        // Read-strategy fixtures declare no checksum.
            },
            "unexpected checksum outcome in measured packets"
        );
        assert_eq!(seen, packets);
        assert_eq!(digest, packets * 0x25);
        let calls = count(match reader {
            Reader::Legacy(r) => r.into_inner(),
            Reader::Protected(r) => r.into_inner(),
        });
        #[cfg(target_os = "linux")]
        assert_eq!(
            kernel,
            Some(calls as u64),
            "kernel counter calibration / unexpected read syscalls"
        );
        Sample {
            seconds,
            calls,
            kernel,
        }
    }
    let target = std::env::var("IRIG106_SMALL_BODY_BENCH_BYTES")
        .ok()
        .map(|v| v.parse::<usize>().unwrap())
        .unwrap_or(16 * 1024 * 1024);
    assert!((524_288..=32 * 1024 * 1024).contains(&target));
    if protected_comparison {
        println!(
            "protected_reader: actual legacy vs owning protected hybrid; matched policy, CPU/features above; common dispatch/evidence harness; no timing gate"
        );
    } else if !checksums {
        println!(
            "small_body benchmark: actual adaptive hybrid (64 KiB, cutoff 4 KiB) versus direct baseline (24-byte header buffer, cutoff 0), median of 3, alternating order; generation/construction/first block initialization excluded; warm cache; EOF read included"
        );
        println!(
            "small_body,size,width_bytes,mode,packets,bytes,source_reads,kernel_read_syscalls,seconds,packets_per_s,MB_per_s"
        );
    }
    let label = if protected_comparison {
        "protected_reader"
    } else if checksums {
        "data_checksum"
    } else {
        "small_body"
    };
    println!(
        "{label}: median of 3 alternating modes; matched bounded fixtures, generation/construction/warm-up excluded; warm-cache informational throughput; checksum/protected 64/512 KiB cases aggregate 16 timed passes per sample for precision"
    );
    let widths: &[usize] = if checksums { &[1, 2, 4] } else { &[0] };
    for (width, case, p) in widths.iter().flat_map(|&width| {
        [28usize, 400, 4096, 65_536, 524_288]
            .into_iter()
            .enumerate()
            .map(move |(case, p)| (width, case, p))
    }) {
        let packets = target / p;
        let total = packets * p;
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let name = format!(
            "irig106-core-small-{}-{stamp}-{p}.bench",
            std::process::id()
        );
        let path = Temp(std::env::temp_dir().join(name));
        let mut output = BufWriter::with_capacity(
            65_536,
            OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&path.0)
                .unwrap(),
        );
        let flag = match width {
            0 => 0,
            1 => 1,
            2 => 2,
            _ => 3,
        };
        let mut bytes = frame(p as u32, 0, 9, flag);
        bytes[8..12].copy_from_slice(&((p - 24 - width) as u32).to_le_bytes());
        if width > 0 {
            let sum: u64 = bytes[24..p - width]
                .iter()
                .enumerate()
                .map(|(i, &b)| u64::from(b) << (8 * (i % width)))
                .sum();
            bytes[p - width..].copy_from_slice(&(sum as u32).to_le_bytes()[..width]);
        }
        let checksum = bytes[..22].chunks_exact(2).fold(0u16, |sum, w| {
            sum.wrapping_add(u16::from_le_bytes([w[0], w[1]]))
        });
        bytes[22..24].copy_from_slice(&checksum.to_le_bytes());
        for _ in 0..packets {
            output.write_all(&bytes).unwrap();
        }
        output.flush().unwrap();
        drop(output);
        let pool = BlockPool::with_defaults().unwrap();
        let mut buf = PacketBuf::new(pool.clone()).unwrap();
        let mut warm = pool.try_begin(1).unwrap();
        drop(warm.try_next_block().unwrap());
        drop(warm);
        let mut samples: [Vec<Sample>; 2] = std::array::from_fn(|_| Vec::with_capacity(3));
        // Aggregate repeated timed passes for the sub-ms large cases; both
        // modes use the same file/work, with construction excluded each pass.
        let repeats = if (checksums || protected_comparison) && p >= 65_536 {
            16
        } else {
            1
        };
        for repetition in 0..3 {
            let mut batch: [Sample; 2] = std::array::from_fn(|_| Sample {
                seconds: 0.0,
                calls: 0,
                kernel: Some(0),
            });
            for pass in 0..repeats {
                for turn in 0..2 {
                    let mode = (case + repetition + pass + turn) % 2;
                    let file = Counted {
                        input: File::open(&path.0).unwrap(),
                        calls: 0,
                    };
                    let policy = if checksums {
                        WholePolicy::new().with_data_checksum_verification(mode == 1)
                    } else if mode == 0 && !protected_comparison {
                        WholePolicy::new()
                            .with_read_ahead_bytes(24)
                            .with_small_body_cutoff(0)
                    } else {
                        WholePolicy::new()
                    };
                    let sample = measure(
                        file,
                        |source| source.calls,
                        &pool,
                        &mut buf,
                        packets,
                        policy,
                        (
                            checksums.then_some(mode == 1),
                            protected_comparison && mode == 1,
                        ),
                    );
                    batch[mode].seconds += sample.seconds;
                    batch[mode].calls += sample.calls;
                    batch[mode].kernel = batch[mode].kernel.zip(sample.kernel).map(|(a, b)| a + b);
                }
            }
            for (mode, sample) in batch.into_iter().enumerate() {
                samples[mode].push(sample);
            }
        }
        let packets = packets * repeats;
        let total = total * repeats;
        for (index, mut group) in samples.into_iter().enumerate() {
            group.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
            let median = &group[1];
            let mode = if protected_comparison {
                if index == 0 {
                    "legacy_hybrid"
                } else {
                    "protected_hybrid"
                }
            } else if checksums {
                if index == 0 {
                    "checksum_off"
                } else {
                    "checksum_on"
                }
            } else if index == 0 {
                "direct"
            } else {
                "adaptive_hybrid_64KiB_cutoff4KiB"
            };
            let kernel = median
                .kernel
                .map_or_else(|| "unsupported".to_owned(), |n| n.to_string());
            println!(
                "{label},{p},{width},{mode},{packets},{total},{},{kernel},{:.6},{:.1},{:.1}",
                median.calls,
                median.seconds,
                packets as f64 / median.seconds,
                total as f64 / median.seconds / 1e6
            );
        }
    }
}

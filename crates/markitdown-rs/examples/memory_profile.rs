use std::time::Instant;

use markitdown_rs::fixtures::generate_mixed_corpus;
use markitdown_rs::{convert_batch_parallel, convert_batch_sequential, ConvertOptions};
use sysinfo::{Pid, ProcessesToUpdate, System};

fn current_rss_kib(sys: &mut System, pid: Pid) -> u64 {
    sys.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
    sys.process(pid).map(|p| p.memory() / 1024).unwrap_or(0)
}

fn main() {
    let pid = Pid::from_u32(std::process::id());
    let mut sys = System::new();
    let opts = ConvertOptions::default();

    let baseline_kib = current_rss_kib(&mut sys, pid);
    println!("baseline_rss_kib={baseline_kib}");

    for count in [1usize, 50usize, 200usize] {
        let corpus = generate_mixed_corpus(count);
        let corpus_bytes: usize = corpus.iter().map(|i| i.bytes.len()).sum();

        let seq_start = Instant::now();
        let seq = convert_batch_sequential(&corpus, &opts);
        let seq_us = seq_start.elapsed().as_micros();
        let rss_after_seq_kib = current_rss_kib(&mut sys, pid);

        let par_start = Instant::now();
        let par = convert_batch_parallel(&corpus, &opts);
        let par_us = par_start.elapsed().as_micros();
        let rss_after_par_kib = current_rss_kib(&mut sys, pid);

        println!(
            "count={count} corpus_bytes={corpus_bytes} seq_ok={}/{} seq_us={seq_us} par_ok={}/{} par_us={par_us} rss_seq_kib={rss_after_seq_kib} rss_par_kib={rss_after_par_kib}",
            seq.succeeded, seq.total, par.succeeded, par.total
        );
    }
}

use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion};
use markitdown_rs::fixtures::{
    generate_mixed_corpus, sample_docx_bytes, sample_html_bytes, sample_pdf_bytes,
    sample_xlsx_bytes,
};
use markitdown_rs::{
    convert_batch_parallel, convert_batch_sequential, convert_bytes, ConvertOptions,
};

fn bench_single_documents(c: &mut Criterion) {
    let opts = ConvertOptions::default();
    let html = sample_html_bytes(1);
    let docx = sample_docx_bytes(1);
    let xlsx = sample_xlsx_bytes(1);
    let pdf = sample_pdf_bytes(
        "DevBox Pure Rust Benchmark Document with reliable PDF text layer extraction",
    );

    let mut group = c.benchmark_group("single_file");
    group.bench_function("html", |b| {
        b.iter(|| convert_bytes("report.html", black_box(&html), &opts))
    });
    group.bench_function("docx", |b| {
        b.iter(|| convert_bytes("spec.docx", black_box(&docx), &opts))
    });
    group.bench_function("xlsx", |b| {
        b.iter(|| convert_bytes("metrics.xlsx", black_box(&xlsx), &opts))
    });
    group.bench_function("pdf", |b| {
        b.iter(|| convert_bytes("brief.pdf", black_box(&pdf), &opts))
    });
    group.finish();
}

fn bench_mixed_batches(c: &mut Criterion) {
    let opts = ConvertOptions::default();
    let mut group = c.benchmark_group("mixed_batch");

    for size in [1usize, 50usize, 200usize] {
        let corpus = generate_mixed_corpus(size);
        group.bench_with_input(BenchmarkId::new("sequential", size), &corpus, |b, data| {
            b.iter(|| convert_batch_sequential(black_box(data), &opts))
        });
        group.bench_with_input(
            BenchmarkId::new("parallel_rayon", size),
            &corpus,
            |b, data| b.iter(|| convert_batch_parallel(black_box(data), &opts)),
        );
    }
    group.finish();
}

criterion_group!(benches, bench_single_documents, bench_mixed_batches);
criterion_main!(benches);

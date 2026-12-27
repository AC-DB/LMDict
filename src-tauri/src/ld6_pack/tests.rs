use std::path::PathBuf;

use super::*;

fn base_pack_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("resources")
        .join("longman6-base.ldpack")
}

#[test]
fn normalization_matches_builder_rules() {
    assert_eq!(normalize_headword("  Don’t   STOP! "), "don't stop!");
    assert_eq!(
        normalize_resource_path(r"\IMG\Abacus.JPG"),
        "img/abacus.jpg"
    );
}

#[test]
fn full_base_pack_meets_contract() {
    let path = base_pack_path();
    if !path.is_file() {
        eprintln!("skipping full pack test: {}", path.display());
        return;
    }
    let reader = PackReader::open(path).expect("open base pack");
    assert_eq!(reader.manifest.pack_type, "base");
    assert_eq!(reader.manifest.entry_count, Some(74_353));
    assert_eq!(reader.manifest.word_count, Some(74_353));
    assert_eq!(reader.manifest.resource_count, Some(1_084));
    assert_eq!(reader.manifest.html_block_count, Some(1_519));

    let exact = reader.lookup_exact("pronunciation").expect("exact lookup");
    assert_eq!(exact.len(), 1);
    assert_eq!(exact[0].headword, "pronunciation");
    assert_eq!(exact[0].entry_id, 50_920);

    let prefix = reader.lookup_prefix("pronun", 10).expect("prefix lookup");
    assert!(!prefix.is_empty());
    assert!(prefix.iter().any(|item| item.headword == "pronunciation"));

    let html = reader.get_entry_html(50_920).expect("read entry html");
    assert_eq!(html.chars().count(), 8_177);
    assert!(html.contains("https://dict.localhost/"));

    let cover = reader
        .get_resource("cover.jpg")
        .expect("lookup cover")
        .expect("cover exists");
    assert_eq!(cover.mime, "image/jpeg");
    assert_eq!(cover.bytes.len(), 103_896);

    let css = reader
        .get_resource("lm6.css")
        .expect("lookup css")
        .expect("css exists");
    assert_eq!(css.mime, "text/css; charset=utf-8");
    assert_eq!(css.bytes.len(), 9_757);

    assert!(
        reader
            .lookup_resource("does/not/exist.mp3")
            .expect("missing resource lookup")
            .is_none()
    );
}

#[test]
fn combined_lookup_preserves_exact_and_prefix_rules() {
    let path = base_pack_path();
    if !path.is_file() {
        eprintln!("skipping combined lookup test: {}", path.display());
        return;
    }
    let reader = PackReader::open(path).expect("open base pack");

    let pronunciation = reader
        .lookup("  Pronunciation ", 30)
        .expect("combined lookup");
    assert_eq!(pronunciation.exact.len(), 1);
    assert_eq!(pronunciation.prefix.len(), 1);
    assert_eq!(pronunciation.prefix[0].headword, "pronunciation");

    let run = reader.lookup("run", 30).expect("capped prefix lookup");
    assert_eq!(run.exact.len(), 1);
    assert_eq!(run.prefix.len(), 30);
    assert!(
        run.prefix
            .iter()
            .all(|item| item.normalized.starts_with("run"))
    );

    let exact_only = reader.lookup("run", 0).expect("exact-only lookup");
    assert_eq!(exact_only.exact.len(), 1);
    assert!(exact_only.prefix.is_empty());

    let missing = reader.lookup("zzzzzz", 30).expect("missing lookup");
    assert!(missing.exact.is_empty());
    assert!(missing.prefix.is_empty());
}

#[test]
#[ignore = "manual lookup performance benchmark"]
fn lookup_benchmark() {
    use std::hint::black_box;
    use std::time::Instant;

    let path = base_pack_path();
    assert!(path.is_file(), "missing base pack: {}", path.display());
    let reader = PackReader::open(path).expect("open base pack");
    let queries = ["pronunciation", "abandon", "run", "a", "zzzzzz"];
    const ITERATIONS: u32 = 2_000;

    for query in queries {
        for _ in 0..50 {
            black_box(reader.lookup(query, 30).expect("warmup lookup"));
        }
        let start = Instant::now();
        let mut result_count = 0usize;
        for _ in 0..ITERATIONS {
            let result = black_box(reader.lookup(query, 30).expect("lookup"));
            result_count += result.exact.len() + result.prefix.len();
        }
        let elapsed = start.elapsed();
        println!(
            "{query:>13}: {:>8.2} us/query (results={})",
            elapsed.as_secs_f64() * 1_000_000.0 / f64::from(ITERATIONS),
            result_count / ITERATIONS as usize
        );
    }
}

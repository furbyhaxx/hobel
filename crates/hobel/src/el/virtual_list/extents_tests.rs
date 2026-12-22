use super::Extents;

#[test]
fn measured_corrections_and_append_match_the_linear_oracle() {
    let mut sums = Extents::default();
    for n in [0, 1, 2, 7, 8, 9, 63, 129, 1024] {
        let mut rows = (0..n)
            .map(|i| ((i * 17) % 41) as f32 * 0.25)
            .collect::<Vec<_>>();
        sums.reset(&rows, 0.0);
        for i in (0..n).rev().step_by(3) {
            sums.replace(i, rows[i], 2.5);
            rows[i] = 2.5;
        }
        for _ in 0..3 {
            let mut flat = vec![0.0];
            for h in &rows {
                flat.push(flat.last().unwrap() + h);
            }
            for (end, &value) in flat.iter().enumerate() {
                assert_eq!(sums.prefix(end), value);
                for edge in [value - 0.125, value, value + 0.125] {
                    assert_eq!(
                        sums.ends_while(|x| x <= edge),
                        flat[1..].partition_point(|&x| x <= edge)
                    );
                    assert_eq!(
                        sums.starts_while(|x| x < edge),
                        flat[..rows.len()].partition_point(|&x| x < edge)
                    );
                }
            }
            sums.push(9.25);
            rows.push(9.25);
        }
    }
}

#[test]
fn logarithmic_probe_count_at_one_million_rows() {
    let mut sums = Extents::default();
    sums.reset(&vec![31.5; 1_000_000], 0.5);
    sums.replace(4, 32.0, 96.0);
    let probes = std::cell::Cell::new(0);
    let count = sums.ends_while(|s| {
        probes.set(probes.get() + 1);
        s <= 31_999_968.0
    });
    assert_eq!(count, 999_997);
    assert!(probes.get() <= 20);
    assert_eq!(sums.prefix(1_000_000), 32_000_064.0);
}

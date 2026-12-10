fn main() {
    let hashes: Vec<_> = (0..16)
        .map(|seed| {
            let scene = hobel_ref::generate::seeded(seed, 8);
            let mut frame = hobel_ref::Frame::new(scene.width, scene.height, false);
            frame.render(&scene);
            (seed, frame.hash())
        })
        .collect();
    println!("{}", serde_json::to_string_pretty(&hashes).unwrap());
}

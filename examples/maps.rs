use image::{Rgb, Rgb32FImage};
fn main() {
    let root = std::path::Path::new("scenes/optics/maps");
    std::fs::create_dir_all(root).unwrap();
    for name in ["white", "black", "compass", "studio", "seam"] {
        let im = Rgb32FImage::from_fn(64, 32, |x, y| {
            Rgb(match name {
                "white" => [1.; 3],
                "black" => [0.; 3],
                "compass" => {
                    [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.], [1., 1., 0.]][x as usize / 16]
                }
                "seam" if !(2..62).contains(&x) => [15., 5., 1.],
                "studio" if (7..11).contains(&x) && (6..10).contains(&y) => [95., 72., 52.],
                "studio" if (36..45).contains(&x) && (8..14).contains(&y) => [6., 10., 18.],
                _ => [0.055, 0.075, 0.13],
            })
        });
        im.save(root.join(format!("{name}.hdr"))).unwrap();
        if name == "studio" {
            im.save(root.join("studio.exr")).unwrap()
        }
    }
}

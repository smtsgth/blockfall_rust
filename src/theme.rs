//! Color themes (design_spec §21). v2.1: all themes use bright colors.

pub type Rgb = [u8; 3];

pub struct Theme {
    pub name: &'static str,
    pub bg_top: Rgb,
    pub bg_bottom: Rgb,
    pub field: Rgb,
    pub grid: Rgb,
    pub frame: Rgb,
    pub text: Rgb,
    pub dim: Rgb,
    pub accent: Rgb,
    pub garbage: Rgb,
    /// Order: I, O, T, S, Z, J, L
    pub pieces: [Rgb; 7],
}

pub const THEMES: [Theme; 7] = [
    Theme {
        name: "SKY",
        bg_top: [232, 244, 255],
        bg_bottom: [196, 224, 250],
        field: [255, 255, 255],
        grid: [222, 231, 242],
        frame: [110, 155, 210],
        text: [28, 48, 80],
        dim: [95, 118, 150],
        accent: [255, 115, 40],
        garbage: [170, 180, 196],
        pieces: [[0, 190, 230], [255, 200, 0], [170, 80, 230], [60, 200, 80], [240, 70, 80], [50, 110, 235], [255, 140, 30]],
    },
    Theme {
        name: "PASTEL",
        bg_top: [252, 240, 248],
        bg_bottom: [222, 234, 252],
        field: [255, 255, 255],
        grid: [236, 228, 240],
        frame: [175, 150, 200],
        text: [70, 58, 95],
        dim: [130, 118, 155],
        accent: [232, 98, 150],
        garbage: [196, 190, 206],
        pieces: [[120, 205, 235], [245, 215, 105], [190, 155, 235], [140, 215, 140], [240, 140, 150], [130, 155, 235], [245, 180, 115]],
    },
    Theme {
        name: "SAKURA",
        bg_top: [255, 243, 247],
        bg_bottom: [255, 218, 232],
        field: [255, 255, 255],
        grid: [248, 226, 234],
        frame: [228, 140, 172],
        text: [108, 40, 70],
        dim: [168, 108, 138],
        accent: [238, 78, 140],
        garbage: [212, 192, 202],
        pieces: [[110, 195, 238], [255, 205, 80], [215, 115, 215], [130, 205, 110], [248, 100, 132], [120, 135, 238], [255, 155, 95]],
    },
    Theme {
        name: "MINT",
        bg_top: [236, 255, 248],
        bg_bottom: [200, 242, 226],
        field: [255, 255, 255],
        grid: [218, 240, 231],
        frame: [80, 178, 148],
        text: [20, 78, 68],
        dim: [88, 138, 128],
        accent: [0, 165, 135],
        garbage: [175, 200, 194],
        pieces: [[0, 195, 210], [250, 205, 35], [150, 110, 230], [55, 195, 105], [240, 95, 95], [55, 125, 230], [250, 145, 45]],
    },
    Theme {
        name: "SUNNY",
        bg_top: [255, 253, 226],
        bg_bottom: [255, 232, 186],
        field: [255, 255, 250],
        grid: [245, 235, 208],
        frame: [238, 165, 45],
        text: [100, 58, 10],
        dim: [160, 118, 68],
        accent: [255, 105, 0],
        garbage: [212, 202, 180],
        pieces: [[35, 185, 240], [255, 210, 0], [200, 85, 210], [95, 195, 55], [248, 75, 55], [65, 98, 230], [255, 140, 0]],
    },
    Theme {
        name: "MONO",
        bg_top: [250, 250, 250],
        bg_bottom: [222, 222, 222],
        field: [255, 255, 255],
        grid: [232, 232, 232],
        frame: [140, 140, 140],
        text: [38, 38, 38],
        dim: [118, 118, 118],
        accent: [30, 30, 30],
        garbage: [205, 205, 205],
        pieces: [[60, 60, 60], [84, 84, 84], [106, 106, 106], [128, 128, 128], [150, 150, 150], [170, 170, 170], [188, 188, 188]],
    },
    Theme {
        name: "COLORBLIND",
        bg_top: [246, 246, 250],
        bg_bottom: [224, 228, 240],
        field: [255, 255, 255],
        grid: [230, 232, 240],
        frame: [128, 134, 160],
        text: [30, 30, 50],
        dim: [108, 110, 135],
        accent: [213, 94, 0],
        garbage: [190, 190, 202],
        // Okabe–Ito palette
        pieces: [[86, 180, 233], [240, 228, 66], [204, 121, 167], [0, 158, 115], [213, 94, 0], [0, 114, 178], [230, 159, 0]],
    },
];

pub fn theme(index: usize) -> &'static Theme {
    &THEMES[index % THEMES.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luma(c: Rgb) -> f32 {
        0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32
    }

    #[test]
    fn all_themes_are_bright_and_readable() {
        for t in &THEMES {
            assert!(luma(t.bg_top) > 200.0 && luma(t.bg_bottom) > 190.0, "{} background", t.name);
            assert!(luma(t.field) > 240.0, "{} field", t.name);
            // dark text on bright field
            assert!(luma(t.field) - luma(t.text) > 150.0, "{} text contrast", t.name);
        }
    }
}

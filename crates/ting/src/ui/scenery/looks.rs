//! What a living theme has beyond its three colours: the scene, the ink it is
//! written in, and the pigments the scene and the bars are coloured with.

/// What moves behind the words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    Garden,
    Veins,
    Seigaiha,
    Petals,
    Bamboo,
    Hills,
    Pond,
    Ocean,
    Rainfall,
    Curtains,
    Glow,
    Cracks,
    Mango,
}

#[derive(Debug)]
pub struct Look {
    pub name: &'static str,
    pub scene: Scene,
    /// Words, quiet words, and a thin line at rest.
    pub ink: u32,
    pub quiet: u32,
    pub line: u32,
    pub pigments: [u32; 5],
}

/// The look a theme of this name has, when it is a living one.
pub fn look(name: &str) -> Option<&'static Look> {
    LOOKS.iter().find(|l| l.name == name)
}

pub const LOOKS: [Look; 13] = [
    Look {
        name: "creme",
        scene: Scene::Garden,
        ink: 0x3b2f2a,
        quiet: 0x75604f,
        line: 0xd0a467,
        pigments: [0xe4572e, 0xeea220, 0x2a9d8f, 0x3d6fb4, 0xd65a8c],
    },
    Look {
        name: "marble",
        scene: Scene::Veins,
        ink: 0x2e2b28,
        quiet: 0x6f6659,
        line: 0xc99f3e,
        pigments: [0xd4a52a, 0xb8892b, 0xe8c766, 0x9a6c14, 0xcfae5e],
    },
    Look {
        name: "porcelain",
        scene: Scene::Seigaiha,
        ink: 0x16294d,
        quiet: 0x566a8e,
        line: 0x86a9de,
        pigments: [0x1f4fa8, 0x3f74c9, 0x7ba3e0, 0x2a5cb4, 0x9dbbe8],
    },
    Look {
        name: "sakura",
        scene: Scene::Petals,
        ink: 0x43262f,
        quiet: 0x835c68,
        line: 0xdb93a8,
        pigments: [0xe87fa0, 0xc75b7f, 0xf09ab3, 0xa8657a, 0xe3a0a8],
    },
    Look {
        name: "matcha",
        scene: Scene::Bamboo,
        ink: 0x2b3a24,
        quiet: 0x5b6c50,
        line: 0x9bb766,
        pigments: [0x6f9a3c, 0x4a7321, 0x93b85a, 0xb98a3e, 0x5d8a4e],
    },
    Look {
        name: "dusk",
        scene: Scene::Hills,
        ink: 0x40263a,
        quiet: 0x7d576f,
        line: 0xdb9a78,
        pigments: [0xe8825a, 0xd9638a, 0x9b5fb0, 0x6d5aa8, 0xeda24f],
    },
    Look {
        name: "koi",
        scene: Scene::Pond,
        ink: 0xdcece4,
        quiet: 0x8fb3a6,
        line: 0x24504a,
        pigments: [0x2f8f74, 0x58b893, 0xff8a4c, 0x8fd6b8, 0xe8a76a],
    },
    Look {
        name: "tide",
        scene: Scene::Ocean,
        ink: 0xdbe6f7,
        quiet: 0x92a8cd,
        line: 0x2a4076,
        pigments: [0x2b6cb8, 0x4a90d9, 0x7fd0e8, 0xa9dcf5, 0xe9d9a4],
    },
    Look {
        name: "rain",
        scene: Scene::Rainfall,
        ink: 0xdbe3ec,
        quiet: 0x97a8ba,
        line: 0x3a4a5e,
        pigments: [0x5f7f9f, 0x86a8c8, 0xb4cfe6, 0x6d90b2, 0xf2b872],
    },
    Look {
        name: "aurora",
        scene: Scene::Curtains,
        ink: 0xdfe6f8,
        quiet: 0x98a4cb,
        line: 0x2e3968,
        pigments: [0x3fe0a0, 0x58b7f0, 0xa77bf3, 0xe07bd8, 0x6ff0b4],
    },
    Look {
        name: "lagoon",
        scene: Scene::Glow,
        ink: 0xd3ecf2,
        quiet: 0x82adba,
        line: 0x1b506e,
        pigments: [0x1fb5c9, 0x4ff2e0, 0x7a8cff, 0xc77bf0, 0x8ff5e6],
    },
    Look {
        name: "kintsugi",
        scene: Scene::Cracks,
        ink: 0xede6da,
        quiet: 0xada18e,
        line: 0x463f4a,
        pigments: [0xe8b84a, 0xf6dc94, 0xc9973a, 0xa8782a, 0xe0a848],
    },
    Look {
        name: "mango",
        scene: Scene::Mango,
        ink: 0xfbe4dc,
        quiet: 0xc495ac,
        line: 0x5c2a5e,
        pigments: [0xff5e7a, 0xff8a3c, 0xffc23c, 0xe0489a, 0x46c8c0],
    },
];

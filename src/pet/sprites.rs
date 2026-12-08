#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpritePose {
    IdleOpen,
    IdleBlink,
    WalkStepA,
    WalkStepB,
    HappyPurr,
    HotSweating,
    HotCritical,
    DarkFlashlight,
    Sleeping,
    Dizzy,
    Ghost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelKind {
    Empty,
    Outline,
    Body,
    BodyShade,
    Belly,
    Eye,
    EyeWhite,
    Blush,
    Mouth,
    Sweat,
    HeatRed,
    TorchBody,
    TorchGlow,
    HeartPink,
    GhostBody,
}

pub fn char_to_pixel(c: char) -> PixelKind {
    match c {
        '.' => PixelKind::Empty,
        '#' => PixelKind::Outline,
        'B' => PixelKind::Body,
        'b' => PixelKind::BodyShade,
        'W' => PixelKind::Belly,
        'E' => PixelKind::Eye,
        'w' => PixelKind::EyeWhite,
        'P' => PixelKind::Blush,
        'M' => PixelKind::Mouth,
        'S' => PixelKind::Sweat,
        'R' => PixelKind::HeatRed,
        'T' => PixelKind::TorchBody,
        'G' => PixelKind::TorchGlow,
        'H' => PixelKind::HeartPink,
        'X' => PixelKind::GhostBody,
        _ => PixelKind::Empty,
    }
}

pub fn pixel_color(kind: PixelKind, pose: SpritePose) -> Option<Rgb> {
    let body = match pose {
        SpritePose::HotSweating => Rgb::new(255, 178, 128),
        SpritePose::HotCritical => Rgb::new(255, 120, 105),
        SpritePose::HappyPurr => Rgb::new(152, 232, 200),
        SpritePose::DarkFlashlight => Rgb::new(124, 152, 224),
        SpritePose::Sleeping => Rgb::new(132, 146, 204),
        SpritePose::Dizzy => Rgb::new(210, 172, 240),
        SpritePose::Ghost => Rgb::new(205, 228, 255),
        _ => Rgb::new(138, 218, 210), // Signature mint-teal Tamagotchi critter
    };
    let shade = match pose {
        SpritePose::HotSweating => Rgb::new(230, 134, 90),
        SpritePose::HotCritical => Rgb::new(225, 75, 68),
        SpritePose::HappyPurr => Rgb::new(108, 198, 164),
        SpritePose::DarkFlashlight => Rgb::new(88, 112, 182),
        SpritePose::Sleeping => Rgb::new(96, 108, 166),
        SpritePose::Dizzy => Rgb::new(168, 128, 205),
        SpritePose::Ghost => Rgb::new(158, 192, 235),
        _ => Rgb::new(92, 176, 170),
    };

    match kind {
        PixelKind::Empty => None,
        PixelKind::Outline => Some(Rgb::new(34, 38, 52)),
        PixelKind::Body => Some(body),
        PixelKind::BodyShade => Some(shade),
        PixelKind::Belly => Some(Rgb::new(244, 248, 246)),
        PixelKind::Eye => Some(Rgb::new(28, 30, 44)),
        PixelKind::EyeWhite => Some(Rgb::new(255, 255, 255)),
        PixelKind::Blush => Some(Rgb::new(255, 138, 164)),
        PixelKind::Mouth => Some(Rgb::new(72, 42, 54)),
        PixelKind::Sweat => Some(Rgb::new(96, 210, 255)),
        PixelKind::HeatRed => Some(Rgb::new(255, 76, 76)),
        PixelKind::TorchBody => Some(Rgb::new(94, 102, 122)),
        PixelKind::TorchGlow => Some(Rgb::new(255, 224, 96)),
        PixelKind::HeartPink => Some(Rgb::new(255, 92, 148)),
        PixelKind::GhostBody => Some(Rgb::new(218, 236, 255)),
    }
}

pub fn sprite_grid(pose: SpritePose) -> [&'static str; 16] {
    match pose {
        SpritePose::IdleOpen => [
            "..##........##..",
            ".#BB#......#BB#.",
            ".#BbB######BbB#.",
            "#BBBBBBBBBBBBBB#",
            "#BBBBBBBBBBBBBB#",
            "#BBwEBBBBBBwEBB#",
            "#BBEEBBBBBBEEBB#",
            "#BPBBBBMMBBBBPB#",
            "#BBBBWWWWWWBBBB#",
            "#BBBWWWWWWWWBBB#",
            "#bBBWWWWWWWWBBb#",
            ".#bBWWWWWWWWBb#.",
            ".#bbBBBBBBBBbb#.",
            "..###BB##BB###..",
            "....#b#..#b#....",
            "....###..###....",
        ],
        SpritePose::IdleBlink => [
            "..##........##..",
            ".#BB#......#BB#.",
            ".#BbB######BbB#.",
            "#BBBBBBBBBBBBBB#",
            "#BBBBBBBBBBBBBB#",
            "#BBBBBBBBBBBBBB#",
            "#BEEEBBBBBBEEEB#",
            "#BPBBBBMMBBBBPB#",
            "#BBBBWWWWWWBBBB#",
            "#BBBWWWWWWWWBBB#",
            "#bBBWWWWWWWWBBb#",
            ".#bBWWWWWWWWBb#.",
            ".#bbBBBBBBBBbb#.",
            "..###BB##BB###..",
            "....#b#..#b#....",
            "....###..###....",
        ],
        SpritePose::WalkStepA => [
            "...##........##.",
            "..#BB#......#BB#",
            "..#BbB######BbB#",
            ".#BBBBBBBBBBBBB#",
            "#BBBBBBBBBBBBBB#",
            "#BBBwEBBBBBBwEB#",
            "#BBBEEBBBBBBEEB#",
            "#BBPBBBBMMBBBPB#",
            "#BBBBWWWWWWBBBB#",
            "#BBBWWWWWWWWBBB#",
            "#bBBWWWWWWWWBBb#",
            ".#bBWWWWWWWWBb#.",
            ".#bbBBBBBBBBbb#.",
            "..###BB##BB###..",
            "...#b#....#b#...",
            "...###..........",
        ],
        SpritePose::WalkStepB => [
            "..##........##..",
            ".#BB#......#BB#.",
            ".#BbB######BbB#.",
            "#BBBBBBBBBBBBBB#",
            "#BBBBBBBBBBBBBB#",
            "#BBBwEBBBBBBwEB#",
            "#BBBEEBBBBBBEEB#",
            "#BBPBBBBMMBBBPB#",
            "#BBBBWWWWWWBBBB#",
            "#BBBWWWWWWWWBBB#",
            "#bBBWWWWWWWWBBb#",
            ".#bBWWWWWWWWBb#.",
            ".#bbBBBBBBBBbb#.",
            "..###BB##BB###..",
            "....#b#...#b#...",
            "..........###...",
        ],
        SpritePose::HappyPurr => [
            "..##..HH....##..",
            ".#BB#HHHH..#BB#.",
            ".#BbB######BbB#.",
            "#BBBBBBBBBBBBBB#",
            "#BBEEBBBBBBEEBB#",
            "#BEBBEEBBEEBBEB#",
            "#BPBBBMMMMBBBPB#",
            "#BPBBWWWWWWBBPB#",
            "#BBBBWWWWWWBBBB#",
            "#bBBWWWWWWWWBBb#",
            ".#bBWWWWWWWWBb#.",
            ".#bbBBBBBBBBbb#.",
            "..###BB##BB###..",
            "...#b#....#b#...",
            "...###....###...",
            "................",
        ],
        SpritePose::HotSweating => [
            "..##........##..",
            ".#BB#......#BB#.",
            ".#BbB######BbB#.",
            "#BBBBBBBBBBBBBB#",
            "#BBSBBBBBBBBSBB#",
            "#BBEEBBBBBBEEBB#",
            "#BEBBEEBBEEBBEB#",
            "#BRRRRMMMMRRRRB#",
            "#BBBBWWWWWWBBBB#",
            "#BBBWWWWWWWWBBB#",
            "#bBBWWWWWWWWBBb#",
            ".#bBWWWWWWWWBb#.",
            ".#bbBBBBBBBBbb#.",
            "..###BB##BB###..",
            "....#b#..#b#....",
            "....###..###....",
        ],
        SpritePose::HotCritical => [
            "..##........##..",
            ".#RR#......#RR#.",
            ".#RBR######RBR#.",
            "#BRBBBBBBBBBBBS#",
            "#BEBBBBBBBBBBEB#",
            "#BBEBBBBBBBBEBB#",
            "#BEBBBRRRRBBBEB#",
            "#BRBBRMMMMRRBBS#",
            "#BBBBRRRRRRBBBB#",
            "#bBBWWWWWWWWBBb#",
            ".#bBWWWWWWWWBb#.",
            ".#bbBBBBBBBBbb#.",
            "..###BB##BB###..",
            "....#b#..#b#....",
            "....###..###....",
            "................",
        ],
        SpritePose::DarkFlashlight => [
            "..##........##..",
            ".#BB#......#BB#.",
            ".#BbB######BbB#.",
            "#BBBBBBBBBBBBBB#",
            "#BBwEBBBBBBwEBB#",
            "#BBEEBBBBBBEEBB#",
            "#BPBBBBMMBBBBPB#",
            "#BBBBWWWWWWBBBB#",
            "#BBBWWWWWWWWBTT#",
            "#bBBWWWWWWWWGGG#",
            ".#bBWWWWWWWWGGG#",
            ".#bbBBBBBBBBbTT#",
            "..###BB##BB###..",
            "....#b#..#b#....",
            "....###..###....",
            "................",
        ],
        SpritePose::Sleeping => [
            "................",
            "................",
            "................",
            "...##......##...",
            "..#BB######BB#..",
            ".#BBBBBBBBBBBB#.",
            "#BBBBBBBBBBBBBB#",
            "#BBEEBBBBBBEEBB#",
            "#BPEBBMMMMBBEPB#",
            "#BBBBWWWWWWBBBB#",
            "#bBBWWWWWWWWBBb#",
            ".#bbBWWWWWWBbb#.",
            "..############..",
            "................",
            "................",
            "................",
        ],
        SpritePose::Dizzy => [
            "..##........##..",
            ".#BB#......#BB#.",
            ".#BbB######BbB#.",
            "#BBBBBBBBBBBBBB#",
            "#BEEBBBBBBBBEEB#",
            "#BEwEBBBBBBEEwB#",
            "#BEEEBBBBBBEEEB#",
            "#BPBBBMMMMBBBPB#",
            "#BBBBWWWWWWBBBB#",
            "#bBBWWWWWWWWBBb#",
            ".#bBWWWWWWWWBb#.",
            ".#bbBBBBBBBBbb#.",
            "..###BB##BB###..",
            "...#b#....#b#...",
            "...###....###...",
            "................",
        ],
        SpritePose::Ghost => [
            "....########....",
            "..##XXXXXXXX##..",
            ".#XXXXXXXXXXXX#.",
            ".#XXXXXXXXXXXX#.",
            "#XXXEEXXXXEEXXX#",
            "#XXXEEXXXXEEXXX#",
            "#XXXXXXXXXXXXXX#",
            "#XXXXXXMMXXXXXX#",
            "#XXXXXXXXXXXXXX#",
            "#XXXXXXXXXXXXXX#",
            "#XXXXXXXXXXXXXX#",
            "#XX##XXXX##XXXX#",
            "#X#..#XX#..#XX#.",
            ".#....##....##..",
            "................",
            "................",
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_sprites_are_16x16() {
        let poses = [
            SpritePose::IdleOpen,
            SpritePose::IdleBlink,
            SpritePose::WalkStepA,
            SpritePose::WalkStepB,
            SpritePose::HappyPurr,
            SpritePose::HotSweating,
            SpritePose::HotCritical,
            SpritePose::DarkFlashlight,
            SpritePose::Sleeping,
            SpritePose::Dizzy,
            SpritePose::Ghost,
        ];
        for pose in poses {
            let g = sprite_grid(pose);
            assert_eq!(g.len(), 16, "pose {:?} row count", pose);
            for (r, row) in g.iter().enumerate() {
                assert_eq!(
                    row.chars().count(),
                    16,
                    "pose {:?} row {} len {}",
                    pose,
                    r,
                    row.chars().count()
                );
            }
        }
    }
}

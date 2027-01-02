// Golden Gate apps/ajustes/src/paginas.rs and paginas3.rs (sidebar_items).
// Keep original grouping and palette. Linux resolves system icons and services.
pub const C_BLUE: u32 = 0x0A84FF;
pub const C_GREEN: u32 = 0x34C759;
pub const C_GRAY: u32 = 0x8E8E93;
pub const C_GRAY_ESCURO: u32 = 0x636366;
pub const C_DARK: u32 = 0x2C2C2E;
pub const C_RED: u32 = 0xFF3B30;
pub const C_PINK: u32 = 0xFF2D55;
pub const C_INDIGO: u32 = 0x5856D6;
pub const C_PURPLE: u32 = 0xAF52DE;
pub const C_CYAN: u32 = 0x32ADE6;
pub const C_ORANGE: u32 = 0xFF9500;
pub const C_TEAL: u32 = 0x30B0C7;
pub const ITEMS: &[(&str, u32, u32)] = &[
    ("wifi", 0, C_BLUE),
    ("bluetooth", 0, C_BLUE),
    ("rede", 0, C_BLUE),
    ("energia", 0, C_GREEN),
    ("geral", 1, C_GRAY),
    ("acessibilidade", 1, C_BLUE),
    ("aparencia", 1, 0x1C1C1E),
    ("dock", 1, 0x1C1C1E),
    ("telas", 1, C_BLUE),
    ("central", 1, C_GRAY),
    ("ilha", 1, 0x1C1C1E),
    ("inteligencia", 1, C_PURPLE),
    ("spotlight", 1, C_GRAY),
    ("fundo", 1, C_TEAL),
    ("protetor", 1, C_CYAN),
    ("notificacoes", 2, C_RED),
    ("som", 2, C_PINK),
    ("foco", 2, C_INDIGO),
    ("tempo", 2, C_INDIGO),
    ("bloqueio", 3, 0x1C1C1E),
    ("privacidade", 3, C_BLUE),
    ("senha", 3, C_PINK),
    ("usuarios", 3, C_BLUE),
    ("jogos", 4, C_GREEN),
    ("nuvem", 4, C_CYAN),
    ("contas", 4, C_BLUE),
    ("teclado", 5, C_GRAY),
    ("mouse", 5, C_GRAY),
    ("trackpad", 5, C_GRAY),
    ("impressoras", 5, C_GRAY),
    ("experimental", 6, C_ORANGE),
    ("conta", 9, C_GRAY),
];

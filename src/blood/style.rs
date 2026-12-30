#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Color(pub u32);
impl Color {
    pub fn hex(rgb: u32) -> Self {
        Self(rgb << 8 | 255)
    }
    pub fn alpha(self, a: f32) -> Self {
        Self(self.0 & !255 | (a.clamp(0., 1.) * 255.).round() as u32)
    }
    pub fn mix(self, c: Self, f: f32) -> Self {
        let a = self.0.to_be_bytes();
        let b = c.0.to_be_bytes();
        Self(u32::from_be_bytes(std::array::from_fn(|i| {
            (a[i] as f32 * (1. - f) + b[i] as f32 * f).round() as u8
        })))
    }
}
#[derive(Clone, Copy, Default)]
pub struct Theme {
    pub dark: bool,
    pub radius: u64,
    pub font_size: u64,
    pub font_size_sm: f32,
    pub control_height: f32,
    pub spacing: f32,
    pub background: Color,
    pub foreground: Color,
    pub muted: Color,
    pub muted_foreground: Color,
    pub border: Color,
    pub ring: Color,
    pub selection: Color,
    pub surface: Color,
    pub accent: Color,
    pub accent_foreground: Color,
    pub secondary: Color,
    pub secondary_foreground: Color,
    pub danger: Color,
    pub success: Color,
    pub warning: Color,
}
impl Theme {
    pub fn is_dark(self) -> bool {
        self.dark
    }
    pub fn with_radius(mut self, r: u64) -> Self {
        self.radius = r;
        self
    }
}
pub enum Align {
    Start,
    Center,
    End,
}
pub enum Side {
    Top,
}
pub enum Place {
    Center,
    At(f32, f32),
}

// Code points in the Windows Segoe Fluent Icons / Segoe MDL2 Assets fonts.
macro_rules! icons {
    ($($name:ident:$value:expr),* $(,)?) => {
        #[derive(Clone,Copy,PartialEq)]
        pub enum IconName {$($name),*}
        impl IconName { pub fn glyph(self)->String {
            char::from_u32(match self { $(Self::$name=>$value),* }).unwrap().to_string()
        }}
    }
}
icons! {
    Alert:0xe7ba, Archive:0xe7b8, ArrowDown:0xe74b, ArrowLeftRight:0xe8ab, ArrowUp:0xe74a,
    Bell:0xea8f, Card:0xe8c7, Check:0xe73e, ChevronDown:0xe70d, ChevronLeft:0xe76b, ChevronRight:0xe76c,
    ChevronUpDown:0xe8cb, Close:0xe711, Cloud:0xe753, Copy:0xe8c8, CreditCard:0xe8c7, Database:0xe968,
    DownloadLine:0xe896, Edit:0xe70f, Eye:0xe7b3, EyeOff:0xed1a, File:0xe7c3, FileArchive:0xe8b7,
    FileCode:0xe943, FileImage:0xeb9f, FileText:0xe8a5, Filter:0xe71c, Folder:0xe8b7, FolderPlus:0xe8f4, Gear:0xe713,
    Globe:0xe774, Info:0xe946,  Key:0xe8d7, Layers:0xe81e, Link:0xe71b, Lock:0xe72e,
    LockKeyhole:0xe72e, Mail:0xe715, Minus:0xe921, Modules:0xe80a, More:0xe712, Paperclip:0xe723,
    Plus:0xe710, Power:0xe7e8, Refresh:0xe72c, Search:0xe721, Server:0xe968, Settings:0xe713,
    ShieldCheck:0xea18, Shuffle:0xe8b1, Sidebar:0xe700, SidebarCollapsed:0xe8a0, Sort:0xe8cb,
    Star:0xe734, Terminal:0xe756, Timer:0xe916, Trash:0xe74d, Undo:0xe7a7, User:0xe77b, Users:0xe716,
    Wallet:0xe8c7, WifiOff:0xeb5e, WindowMaximize:0xe922, WindowRestore:0xe923
}

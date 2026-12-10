//! ANSI text styling

/// A type that can wrap an item in a style
pub trait StyleWrapper {
    /// The type used for opening the style
    type Begin: std::fmt::Display;
    /// The type used for finishing the style
    type End: std::fmt::Display;

    /// Gives the style opener
    fn begin(&self) -> Self::Begin;
    /// Gives the style closer
    fn end(&self) -> Self::End;

    /// Constructs a [`Styled`] for this type
    fn style<T>(&self, what: T) -> Styled<'_, T, Self> {
        Styled {
            style: self,
            inner: what,
        }
    }

    /// Constructs a [`Styled`] for this type
    fn alt_style<T>(&self, what: T) -> AltStyled<'_, T, Self> {
        AltStyled {
            style: self,
            inner: what,
        }
    }

    /// Constructs a [`Styled`] for this type
    fn style_dbg<T>(&self, what: T) -> StyledDebug<'_, T, Self> {
        StyledDebug {
            style: self,
            inner: what,
        }
    }
}

/// Encloses `T` with the styling of `U`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Styled<'style, T, U>
where
    U: ?Sized + StyleWrapper,
{
    /// The style to wrap [`Self::inner`] with
    style: &'style U,
    /// The content being styled
    inner: T,
}

impl<T: std::fmt::Display, U: StyleWrapper> std::fmt::Display for Styled<'_, T, U> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}{}{}",
            self.style.begin(),
            self.inner,
            self.style.end()
        )
    }
}

/// Encloses `T` with the styling of `U`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AltStyled<'style, T, U>
where
    U: ?Sized + StyleWrapper,
{
    /// The style to wrap [`Self::inner`] with
    style: &'style U,
    /// The content being styled
    inner: T,
}

impl<T: std::fmt::Display, U: StyleWrapper> std::fmt::Display for AltStyled<'_, T, U> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if f.alternate() {
            self.style.begin().fmt(f)?;
            self.inner.fmt(f)?;
            self.style.end().fmt(f)
        } else {
            self.inner.fmt(f)
        }
    }
}

/// Encloses `T` with the styling of `U`
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StyledDebug<'style, T, U>
where
    U: ?Sized + StyleWrapper,
{
    /// The style to wrap [`Self::inner`] with
    style: &'style U,
    /// The content being styled
    inner: T,
}

impl<T: std::fmt::Debug, U: StyleWrapper> std::fmt::Display for StyledDebug<'_, T, U> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}{:?}{}",
            self.style.begin(),
            self.inner,
            self.style.end()
        )
    }
}

/// An ANSI color
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum Color {
    /// 3-bit black
    Black = 0,
    /// 3-bit red
    Red,
    /// 3-bit green
    Green,
    /// 3-bit yellow
    Yellow,
    /// 3-bit blue
    Blue,
    /// 3-bit magenta
    Magenta,
    /// 3-bit cyan
    Cyan,
    /// 3-bit white
    White,
    /// Reset the color
    #[default]
    Default = 9,
    /// 3-bit black - bright
    BrightBlack = 60,
    /// 3-bit red - bright
    BrightRed,
    /// 3-bit green - bright
    BrightGreen,
    /// 3-bit yellow - bright
    BrightYellow,
    /// 3-bit blue - bright
    BrightBlue,
    /// 3-bit magenta - bright
    BrightMagenta,
    /// 3-bit cyan - bright
    BrightCyan,
    /// 3-bit white - bright
    BrightWhite,
    /// 8-bit color
    Byte(u8),
    /// 24-bit truecolor
    Rgb(u8, u8, u8),
}

impl Color {
    /// Copied from [`std::mem::discriminant`](https://doc.rust-lang.org/std/mem/fn.discriminant.html#accessing-the-numeric-value-of-the-discriminant) example
    const fn discriminant(&self) -> u8 {
        // SAFETY: Because `Self` is marked `repr(u8)`, its layout is a `repr(C)` `union`
        // between `repr(C)` structs, each of which has the `u8` discriminant as its first
        // field, so we can read the discriminant without offsetting the pointer.
        unsafe { *<*const _>::from(self).cast::<u8>() }
    }
}

/// An ANSI style
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Style {
    /// Bitflags defining bold, italic, underline, and strikethrough
    pub flags: u8,
    /// The foreground color
    pub color: Option<Color>,
    /// The background color
    pub background: Option<Color>,
}

impl std::ops::BitOr for Style {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self {
            flags: self.flags | rhs.flags,
            color: rhs.color.or(self.color),
            background: rhs.background.or(self.background),
        }
    }
}

impl std::ops::BitOrAssign for Style {
    fn bitor_assign(&mut self, rhs: Self) {
        *self = *self | rhs;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnsiStyleError {
    MissingCircumfix,
    ParseInt(std::num::ParseIntError),
    UnknownColorMode(u8),
}

impl std::str::FromStr for Style {
    type Err = AnsiStyleError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        enum State {
            Normal,

            SetFg,
            SetBg,

            SetFgByte,
            SetBgByte,

            SetFgRgbRed,
            SetFgRgbGreen(u8),
            SetFgRgbBlue(u8, u8),

            SetBgRgbRed,
            SetBgRgbGreen(u8),
            SetBgRgbBlue(u8, u8),
        }
        let inner = s
            .strip_circumfix("\x1b[", 'm')
            .ok_or(AnsiStyleError::MissingCircumfix)?;
        let mut acc = Style::new();
        let mut state = State::Normal;
        for code in inner.split(';') {
            let code: u8 = code.parse().map_err(AnsiStyleError::ParseInt)?;
            match state {
                State::Normal => match code {
                    0 => acc = Style::new(),
                    1 => acc.set_bold(),
                    2 => acc.set_faint(),
                    3 => acc.set_italic(),
                    4 => acc.set_underline(),

                    9 => acc.set_strikethrough(),

                    22 => {
                        acc.clear_bold();
                        acc.clear_faint();
                    }
                    23 => acc.clear_italic(),
                    24 => acc.clear_underline(),

                    29 => acc.clear_strikethrough(),

                    30 => acc.color = Some(Color::Black),
                    31 => acc.color = Some(Color::Red),
                    32 => acc.color = Some(Color::Green),
                    33 => acc.color = Some(Color::Yellow),
                    34 => acc.color = Some(Color::Blue),
                    35 => acc.color = Some(Color::Magenta),
                    36 => acc.color = Some(Color::Cyan),
                    37 => acc.color = Some(Color::White),
                    38 => state = State::SetFg,
                    39 => acc.color = Some(Color::Default),
                    40 => acc.background = Some(Color::Black),
                    41 => acc.background = Some(Color::Red),
                    42 => acc.background = Some(Color::Green),
                    43 => acc.background = Some(Color::Yellow),
                    44 => acc.background = Some(Color::Blue),
                    45 => acc.background = Some(Color::Magenta),
                    46 => acc.background = Some(Color::Cyan),
                    47 => acc.background = Some(Color::White),
                    48 => state = State::SetBg,
                    49 => acc.background = Some(Color::Default),

                    90 => acc.color = Some(Color::BrightBlack),
                    91 => acc.color = Some(Color::BrightRed),
                    92 => acc.color = Some(Color::BrightGreen),
                    93 => acc.color = Some(Color::BrightYellow),
                    94 => acc.color = Some(Color::BrightBlue),
                    95 => acc.color = Some(Color::BrightMagenta),
                    96 => acc.color = Some(Color::BrightCyan),
                    97 => acc.color = Some(Color::BrightWhite),

                    100 => acc.background = Some(Color::BrightBlack),
                    101 => acc.background = Some(Color::BrightRed),
                    102 => acc.background = Some(Color::BrightGreen),
                    103 => acc.background = Some(Color::BrightYellow),
                    104 => acc.background = Some(Color::BrightBlue),
                    105 => acc.background = Some(Color::BrightMagenta),
                    106 => acc.background = Some(Color::BrightCyan),
                    107 => acc.background = Some(Color::BrightWhite),

                    _ => {}
                },

                State::SetFg => match code {
                    2 => state = State::SetFgRgbRed,
                    5 => state = State::SetFgByte,
                    _ => return Err(AnsiStyleError::UnknownColorMode(code)),
                },
                State::SetBg => match code {
                    2 => state = State::SetBgRgbRed,
                    5 => state = State::SetBgByte,
                    _ => return Err(AnsiStyleError::UnknownColorMode(code)),
                },

                State::SetFgByte => {
                    acc.color = Some(Color::Byte(code));
                    state = State::Normal;
                }
                State::SetBgByte => {
                    acc.background = Some(Color::Byte(code));
                    state = State::Normal;
                }

                State::SetFgRgbRed => {
                    state = State::SetFgRgbGreen(code);
                }
                State::SetBgRgbRed => {
                    state = State::SetBgRgbGreen(code);
                }

                State::SetFgRgbGreen(r) => {
                    state = State::SetFgRgbBlue(r, code);
                }
                State::SetBgRgbGreen(r) => {
                    state = State::SetBgRgbBlue(r, code);
                }

                State::SetFgRgbBlue(r, g) => {
                    acc.color = Some(Color::Rgb(r, g, code));
                    state = State::Normal;
                }
                State::SetBgRgbBlue(r, g) => {
                    acc.background = Some(Color::Rgb(r, g, code));
                    state = State::Normal;
                }
            }
        }
        Ok(acc)
    }
}

impl Style {
    /// Bitflag for [`Style::flags`] representing the bold style
    const BOLD_FLAG: u8 = 1;
    /// Bitflag for [`Style::flags`] representing the faint style
    const FAINT_FLAG: u8 = 2;
    /// Bitflag for [`Style::flags`] representing the italic style
    const ITALIC_FLAG: u8 = 4;
    /// Bitflag for [`Style::flags`] representing the underline style
    const UNDERLINE_FLAG: u8 = 8;
    /// Bitflag for [`Style::flags`] representing the strikethrough style
    const STRIKETHROUGH_FLAG: u8 = 16;

    /// Construct a new, default [`Style`]
    #[must_use]
    pub const fn new() -> Self {
        Self {
            flags: 0,
            color: None,
            background: None,
        }
    }

    pub const fn set_bold(&mut self) {
        self.flags |= Self::BOLD_FLAG;
    }
    pub const fn clear_bold(&mut self) {
        self.flags &= !Self::BOLD_FLAG;
    }

    pub const fn set_faint(&mut self) {
        self.flags |= Self::FAINT_FLAG;
    }
    pub const fn clear_faint(&mut self) {
        self.flags &= !Self::FAINT_FLAG;
    }

    pub const fn set_italic(&mut self) {
        self.flags |= Self::ITALIC_FLAG;
    }
    pub const fn clear_italic(&mut self) {
        self.flags &= !Self::ITALIC_FLAG;
    }

    pub const fn set_underline(&mut self) {
        self.flags |= Self::UNDERLINE_FLAG;
    }
    pub const fn clear_underline(&mut self) {
        self.flags &= !Self::UNDERLINE_FLAG;
    }

    pub const fn set_strikethrough(&mut self) {
        self.flags |= Self::STRIKETHROUGH_FLAG;
    }
    pub const fn clear_strikethrough(&mut self) {
        self.flags &= !Self::STRIKETHROUGH_FLAG;
    }

    /// Make this style bold
    #[must_use]
    pub const fn bold(mut self, value: bool) -> Self {
        if value {
            self.set_bold();
        } else {
            self.clear_bold();
        }
        self
    }

    /// Make this style faint (NOTE: ending this mode will also end bold)
    #[must_use]
    pub const fn faint(mut self, value: bool) -> Self {
        if value {
            self.set_faint();
        } else {
            self.clear_faint();
        }
        self
    }

    /// Make this style italic
    #[must_use]
    pub const fn italic(mut self, value: bool) -> Self {
        if value {
            self.set_italic();
        } else {
            self.clear_italic();
        }
        self
    }

    /// Make this style underline
    #[must_use]
    pub const fn underline(mut self, value: bool) -> Self {
        if value {
            self.set_underline();
        } else {
            self.clear_underline();
        }
        self
    }

    /// Make this style strikethrough
    #[must_use]
    pub const fn strikethrough(mut self, value: bool) -> Self {
        if value {
            self.set_strikethrough();
        } else {
            self.clear_strikethrough();
        }
        self
    }

    /// Set the foreground color for this style
    #[must_use]
    pub const fn foreground(mut self, value: Color) -> Self {
        self.color = Some(value);
        self
    }

    /// Set the background color for this style
    #[must_use]
    pub const fn background(mut self, value: Color) -> Self {
        self.background = Some(value);
        self
    }
}

impl StyleWrapper for Style {
    type Begin = BeginStyle;
    type End = EndStyle;

    fn begin(&self) -> Self::Begin {
        BeginStyle(*self)
    }

    fn end(&self) -> Self::End {
        EndStyle(*self)
    }
}

/// Creates the ANSI sequence for starting a styled segment
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct BeginStyle(Style);

impl std::fmt::Display for BeginStyle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        const SEP: &str = ";";
        let Self(Style {
            flags,
            color,
            background,
        }) = *self;
        if flags != 0 || color.is_some() || background.is_some() {
            let mut has_prev = false;
            f.write_str("\x1b[")?;
            for (flag, code) in [
                (flags & Style::BOLD_FLAG != 0, "1"),
                (flags & Style::ITALIC_FLAG != 0, "3"),
                (flags & Style::UNDERLINE_FLAG != 0, "4"),
                (flags & Style::STRIKETHROUGH_FLAG != 0, "9"),
            ] {
                if flag {
                    if has_prev {
                        f.write_str(SEP)?;
                    }
                    f.write_str(code)?;
                    has_prev = true;
                }
            }
            if let Some(color) = color {
                if has_prev {
                    f.write_str(SEP)?;
                }
                match color {
                    Color::Byte(code) => write!(f, "38;5;{code}")?,
                    Color::Rgb(r, g, b) => write!(f, "38;2;{r};{g};{b}")?,
                    color => {
                        #[expect(
                            clippy::arithmetic_side_effects,
                            reason = "Because we have handled the Id and Rgb variants, this branch cannot be either of those. \
                                      The greatest discriminant of any non-Id, non-Rgb variant in Color is 67 (`BrightWhite`). \
                                      Observe: 67+30=97. We know 97 <= 255, therefore it fits inside u8 without overflowing."
                        )]
                        let code = color.discriminant() + 30;
                        write!(f, "{code}")?;
                    }
                }
                has_prev = true;
            }
            if let Some(background) = background {
                if has_prev {
                    f.write_str(SEP)?;
                }
                match background {
                    Color::Byte(code) => write!(f, "48;5;{code}")?,
                    Color::Rgb(r, g, b) => write!(f, "48;2;{r};{g};{b}")?,
                    background => {
                        #[expect(
                            clippy::arithmetic_side_effects,
                            reason = "Because we have handled the Id and Rgb variants, this branch cannot be either of those. \
                                      The greatest discriminant of any non-Id, non-Rgb variant in Color is 67 (`BrightWhite`). \
                                      Observe: 67+40=107. We know 107 <= 255, therefore it fits inside u8 without overflowing."
                        )]
                        let code = background.discriminant() + 40;
                        write!(f, "{code}")?;
                    }
                }
            }
            f.write_str("m")?;
        }
        Ok(())
    }
}

/// Creates the ANSI sequence for ending (undoing) a styled segment
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct EndStyle(Style);

impl std::fmt::Display for EndStyle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        const SEP: &str = ";";
        let Self(Style {
            flags,
            color,
            background,
        }) = *self;
        if flags != 0 || color.is_some() || background.is_some() {
            let mut has_prev = false;
            f.write_str("\x1b[")?;
            for (flag, code) in [
                (flags & Style::BOLD_FLAG != 0, "22"),
                (flags & Style::ITALIC_FLAG != 0, "23"),
                (flags & Style::UNDERLINE_FLAG != 0, "24"),
                (flags & Style::STRIKETHROUGH_FLAG != 0, "29"),
                (color.is_some(), "39"),
                (background.is_some(), "49"),
            ] {
                if flag {
                    if has_prev {
                        f.write_str(SEP)?;
                    }
                    f.write_str(code)?;
                    has_prev = true;
                }
            }
            f.write_str("m")?;
        }
        Ok(())
    }
}
